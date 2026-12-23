import { useEffect, useState } from 'react';
import { getVersionInfo } from '../api/client';
import type { VersionInfo } from '../api/types';

// specs/033-agent-release-distribution (US2, FR-006/FR-007/FR-011): se muestra en la raíz del
// sitio del Worker cuando la URL no lleva un `InstanceId` — ver App.tsx, gate por
// `import.meta.env.VITE_DEPLOY_TARGET === 'worker'`. No usa `react-router` (no hay nada que
// navegar todavía sin una instancia) ni requiere autenticación.
//
// Rediseño "tipo Apple" (petición del usuario, ver skill `design`): contenido verificado contra
// el código real (ver InfoProducto/LandingPage/contenido-landing-page.md) — nada aspiracional,
// incluidas las limitaciones/funciones a medias (sección "Qué no está implementado todavía").
// CSS propio bajo `.landing-v2` en styles.css (constitución del proyecto prohíbe Tailwind).

type LoadState = { status: 'loading' } | { status: 'ready'; info: VersionInfo | null } | { status: 'error' };

const PLATFORM_LABELS: { key: keyof VersionInfo['downloads']; label: string; icon: 'windows' | 'linux' | 'apple' }[] = [
  { key: 'windows', label: 'Windows', icon: 'windows' },
  { key: 'linux', label: 'Linux', icon: 'linux' },
  { key: 'macosIntel', label: 'macOS (Intel)', icon: 'apple' },
  { key: 'macosAppleSilicon', label: 'macOS (Apple Silicon)', icon: 'apple' },
];

function PlatformIcon({ kind }: { kind: 'windows' | 'linux' | 'apple' }) {
  if (kind === 'windows') {
    return (
      <svg viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
        <rect x="2" y="3" width="20" height="14" rx="2" />
        <path d="M8 21h8M12 17v4" />
      </svg>
    );
  }
  if (kind === 'linux') {
    return (
      <svg viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
        <path d="M12 2a5 5 0 015 5c0 2-1 3-1 5v2H8v-2c0-2-1-3-1-5a5 5 0 015-5z" />
        <path d="M6 19c1-1 3-1.5 6-1.5S17 18 18 19" />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <path d="M16.5 2c.3 1.4-.2 2.9-1 4-1 1.2-2.4 1.9-3.8 1.8-.3-1.4.2-2.9 1.1-3.9C13.7 2.7 15.1 2 16.5 2z" />
      <path d="M20.5 17.2c-.6 1.3-1 1.9-1.8 3-1.1 1.6-2.7 3.6-4.6 3.6-1.7 0-2.2-1.1-4.5-1.1s-2.9 1.1-4.5 1.1c-1.9 0-3.4-1.8-4.5-3.4C-1 15.6-.8 9.8 3 7.4c1.3-.8 2.9-1.2 4.3-.2.9.6 1.6.6 2.5 0 1.6-1 3.8-.9 5.2.3.8.6 1.4 1.5 1.7 2.3-2.4 1.4-2.1 4.9 1.2 7.4z" />
    </svg>
  );
}

function CheckIcon() {
  return (
    <svg viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round">
      <path d="M20 6L9 17l-5-5" />
    </svg>
  );
}

function WarnIcon() {
  return (
    <svg viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <path d="M12 9v4m0 4h.01M10.3 3.9L1.8 18a2 2 0 001.7 3h17a2 2 0 001.7-3L13.7 3.9a2 2 0 00-3.4 0z" />
    </svg>
  );
}

const FEATURE_GROUPS: { title: string; iconPath: string; items: { title: string; text: string }[] }[] = [
  {
    title: 'Captura y clasificación',
    iconPath: 'M4 2h16v20H4zM12 18v.5',
    items: [
      { title: 'Bot de Telegram', text: 'envías la foto de un ticket y en segundos aparece extraído: comercio, fecha, líneas, importes.' },
      { title: 'Extracción por IA', text: 'un modelo de visión lee el ticket y clasifica cada línea; tú eliges el proveedor.' },
      { title: 'Revisión y edición', text: 'cada ticket pasa por una pantalla de revisión antes de darse por bueno.' },
      { title: 'Catálogo de artículos', text: 'los productos se agrupan con IVA y categoría para informes con sentido.' },
    ],
  },
  {
    title: 'Cuentas y bancos',
    iconPath: 'M2 5h20v14H2zM2 10h20',
    items: [
      { title: 'Reparto de gastos', text: 'cada ticket se divide entre miembros de la familia; se lleva la cuenta de quién debe.' },
      { title: 'Importación de extractos', text: 'sube un CSV de tu banco y el agente detecta duplicados y genera los gastos.' },
      { title: 'Gastos periódicos', text: 'recibos recurrentes (alquiler, suministros, suscripciones) se generan solos.' },
    ],
  },
  {
    title: 'Gestión familiar',
    iconPath: 'M12 7a4 4 0 100 8 4 4 0 000-8zM4.5 21a7.5 7.5 0 0115 0',
    items: [
      { title: 'Miembros', text: 'cada persona de la familia tiene su propio usuario, con permisos.' },
      { title: 'Dashboard e informes', text: 'gráficas de gasto por categoría, periodo y miembro, exportables a CSV.' },
      { title: 'Ajustes', text: 'proveedores de IA, catálogo y configuración general, todo editable sin tocar ficheros.' },
    ],
  },
  {
    title: 'Copias de seguridad',
    iconPath: 'M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6l7-3z',
    items: [
      { title: 'Copia diaria automática', text: 'con retención configurable; las copias antiguas se borran solas.' },
      { title: 'Restaurar por Telegram', text: 'envía al bot un fichero de copia por chat para restaurarlo.' },
      { title: 'Cifrado de extremo a extremo', text: 'el portal solo transporta bytes cifrados, nunca los lee.' },
    ],
  },
];

const FAQ_ITEMS: { q: string; a: string }[] = [
  { q: '¿Puedo acceder desde el móvil?', a: 'Sí — el portal es una web normal, sin nada que instalar en el móvil. Solo necesitas tu código de instancia.' },
  { q: 'He perdido mi código de instancia, ¿cómo lo recupero?', a: 'Está en el log del agente al arrancar (stdout.log en la carpeta de logs), o en la consola si lo ejecutas manualmente.' },
  { q: '¿Cómo actualizo el agente a una versión nueva?', a: 'Descarga el nuevo binario de esta misma página y sustituye el anterior (mismo --data-dir, tus datos no se tocan). Si lo tienes como servicio, reinstálalo con el binario nuevo.' },
  { q: '¿Qué pasa si apago mi ordenador?', a: 'El agente deja de estar disponible mientras esté apagado — es una aplicación local, no un servicio en la nube. En cuanto lo enciendas y el agente arranque, tu acceso se restablece solo.' },
  { q: '¿Mis datos pasan por el portal?', a: 'No en claro. El portal solo retransmite bytes ya cifrados entre tu navegador y tu agente — no puede leerlos ni los almacena.' },
  { q: '¿Puedo usar Claude Code o Codex como modelo de IA?', a: 'Claude Code CLI aparece como opción y su conexión se puede probar, pero el procesamiento real de tickets con esa vía todavía no está terminado — hoy se usa Groq, GLM-4V o cualquier proveedor compatible con OpenAI. Codex no está disponible todavía.' },
  { q: '¿Puedo importar el extracto en PDF directamente?', a: 'No por ahora — tiene que ser un CSV con el formato de la sección de extractos bancarios. Conviértelo antes de subirlo.' },
];

const ROADMAP_ITEMS: { title: string; text: string; span2?: boolean }[] = [
  { title: 'Varias instancias como servicio (Windows)', text: 'Limitación de script conocida — ver la sección de varias instancias más arriba.' },
  { title: 'Conciliación bancaria con score de confianza', text: 'Vincular un movimiento a un gasto periódico ya existente, con distintos niveles de coincidencia — esto ni siquiera llegó a construirse en la aplicación original; hoy la única conciliación es la directa 1:1 de extractos.', span2: true },
];

export function LandingPage() {
  const [state, setState] = useState<LoadState>({ status: 'loading' });

  useEffect(() => {
    let cancelled = false;
    getVersionInfo()
      .then((info) => {
        if (!cancelled) setState({ status: 'ready', info });
      })
      .catch(() => {
        if (!cancelled) setState({ status: 'error' });
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const origin = window.location.origin;

  return (
    <div className="landing-v2">
      {/* ===== Nav ===== */}
      <nav className="l-topnav">
        <div className="l-brand">
          <span className="l-brand-mark">
            <svg viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
              <path d="M3 10l9-6 9 6" />
              <path d="M5 9v10h14V9" />
            </svg>
          </span>
          Gastos Familiares
        </div>
        <div className="l-topnav-spacer" />
        <div className="l-topnav-links">
          <a href="#que-es">Producto</a>
          <a href="#ia">Modelos de IA</a>
          <a href="#instalacion">Instalación</a>
          <a href="#faq">FAQ</a>
        </div>
        <a className="l-btn l-btn-accent" href="#descargar">
          Descargar
        </a>
      </nav>

      {/* WCAG 2.2 1.3.1 (T08/051, confirmed by a live Lighthouse audit, landmark-one-main): the
          landing had no <main> landmark at all (unlike the app shell, fixed via Layout.tsx) — the
          hero through the last content section before the footer is the page's single main
          region. */}
      <main>
      {/* ===== Hero ===== */}
      <header className="l-hero">
        <div className="l-hero-inner">
          <span className="l-hero-eyebrow">
            <span className="l-dot" /> Agente local · portal cifrado de extremo a extremo
          </span>
          <h1>
            Gastos Familiares
            <br />
            <em>vive en tu ordenador,</em>
            <br />
            no en la nube.
          </h1>
          <p className="l-hero-sub">
            El agente es un pequeño programa que instalas en tu propio ordenador. Guarda todos tus datos —
            tickets, gastos, cuentas — localmente, en tu máquina, y se conecta a este portal para que puedas
            consultarlos y gestionarlos desde el navegador, desde donde quieras.
          </p>
          <div className="l-hero-cta">
            <a className="l-btn l-btn-accent l-btn-lg" href="#descargar">
              Descargar el agente
            </a>
            <a className="l-btn l-btn-ghost l-btn-lg" href="#que-es">
              Ver qué hace ↓
            </a>
          </div>
          <p className="l-hero-note">Windows · Linux · macOS — gratis, sin cuenta en la nube</p>
        </div>
        <div className="l-hero-visual l-wrap">
          <div className="l-flow-diagram">
            <div className="l-flow-box">
              <div className="l-flow-icon">
                <svg viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                  <rect x="2" y="4" width="20" height="14" rx="2" />
                  <path d="M8 21h8M12 18v3" />
                </svg>
              </div>
              <h2>Tu ordenador</h2>
              <p>El agente + tu base de datos, tickets y copias de seguridad</p>
            </div>
            <div className="l-flow-arrow">
              <svg viewBox="0 0 24 8" fill="none">
                <path d="M0 4h30M27 1l3 3-3 3" stroke="currentColor" strokeWidth="1.5" />
              </svg>
            </div>
            <div className="l-flow-box">
              <div className="l-flow-icon">
                <svg viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                  <rect x="4" y="2" width="16" height="20" rx="3" />
                  <path d="M9 6h6" />
                </svg>
              </div>
              <h2>Este portal</h2>
              <p>Solo retransmite bytes cifrados — nunca ve tus datos en claro</p>
            </div>
            <div className="l-flow-arrow">
              <svg viewBox="0 0 24 8" fill="none">
                <path d="M0 4h30M27 1l3 3-3 3" stroke="currentColor" strokeWidth="1.5" />
              </svg>
            </div>
            <div className="l-flow-box">
              <div className="l-flow-icon">
                <svg viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                  <circle cx="12" cy="8" r="4" />
                  <path d="M4 21c0-4 3.6-7 8-7s8 3 8 7" />
                </svg>
              </div>
              <h2>Tu familia</h2>
              <p>Entra desde cualquier navegador con vuestro código de instancia</p>
            </div>
          </div>
          <p className="l-flow-caption">
            El agente se conecta al portal por su cuenta, en cuanto arranca — no hace falta abrir puertos en tu
            router ni configurar nada en tu red.
          </p>
        </div>
      </header>

      {/* ===== Pilares (arco narrativo, barra Mercury: tesis→pilares concretos→prueba técnica)
           Las 4 afirmaciones de abajo no son nuevas — son las mismas ya verificadas y repetidas
           más abajo en "Qué es"/"Cómo funciona" (local), "Cómo funciona"/backups (cifrado),
           "MCP" (~106 herramientas) y "Modelos de IA" (elección de proveedor); aquí solo se
           adelantan y se les da peso tipográfico propio, en vez de competir con 13 anclas. */}
      <section id="pilares" className="l-section l-pillars-section">
        <div className="l-wrap">
          <div className="l-pillars-grid">
            <div className="l-pillar">
              <span className="l-pillar-num">01</span>
              <h3>En tu ordenador</h3>
              <p>Tu base de datos, tickets y copias de seguridad viven en una carpeta local — nunca en un servidor de terceros.</p>
            </div>
            <div className="l-pillar">
              <span className="l-pillar-num">02</span>
              <h3>Cifrado de extremo a extremo</h3>
              <p>El portal solo retransmite bytes cifrados entre tu navegador y tu agente — nunca los lee ni los guarda.</p>
            </div>
            <div className="l-pillar">
              <span className="l-pillar-num">03</span>
              <h3>~106 herramientas MCP</h3>
              <p>Tu asistente de IA puede consultar y operar la app entera — tickets, repartos, catálogo, informes — con permisos reales.</p>
            </div>
            <div className="l-pillar">
              <span className="l-pillar-num">04</span>
              <h3>Eliges tú la IA</h3>
              <p>Groq, GLM-4V o cualquier proveedor compatible con OpenAI — sin atarte a uno solo.</p>
            </div>
          </div>
        </div>
      </section>

      {/* ===== Qué es ===== */}
      <section id="que-es" className="l-section">
        <div className="l-wrap">
          <div className="l-section-head center">
            <span className="l-kicker">Qué es</span>
            <h2 className="l-section-title">Todo lo que ya hace, en un solo sitio</h2>
            <p className="l-section-sub">
              Capturas un ticket con el móvil, una IA lo lee y lo clasifica, y tu familia consulta el resultado
              desde un panel web. Todo vive en tu propio ordenador — nunca en un servidor de terceros.
            </p>
          </div>

          <div className="l-bento">
            {FEATURE_GROUPS.map((group) => (
              <div className="l-bento-group" key={group.title}>
                <div className="l-bento-group-head">
                  <span className="l-bento-group-icon">
                    <svg viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                      <path d={group.iconPath} />
                    </svg>
                  </span>
                  <h3>{group.title}</h3>
                </div>
                <ul className="l-feat-list">
                  {group.items.map((item) => (
                    <li key={item.title}>
                      <CheckIcon />
                      <span>
                        <b>{item.title}</b> — {item.text}
                      </span>
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </div>
        </div>
      </section>

      {/* ===== Modelos de IA ===== */}
      <section id="ia" className="l-section l-section-alt">
        <div className="l-wrap">
          <div className="l-section-head center">
            <span className="l-kicker">Modelos de IA</span>
            <h2 className="l-section-title l-section-title--sub">Eliges tú qué IA lee tus tickets</h2>
            <p className="l-section-sub">
              Visión (lee la foto) y Texto (interpreta datos) son dos servicios independientes, cada uno
              configurable por su cuenta. Los dos hablan el protocolo estándar de OpenAI — por eso cualquier
              proveedor compatible funciona, no solo los de la lista.
            </p>
          </div>

          <div className="l-ia-grid">
            <div className="l-ia-card">
              <h3>Visión — lectura de tickets</h3>
              <p className="l-ia-caption">Lee la foto y extrae comercio, fecha, líneas e importes.</p>
              <div className="l-ia-row">
                <div>
                  <div className="l-ia-row-name">Groq</div>
                  <div className="l-ia-row-model">Llama 4 Scout — meta-llama/llama-4-scout-17b-16e-instruct</div>
                </div>
                <span className="l-ia-badge l-ia-badge-default">Por defecto</span>
              </div>
              <div className="l-ia-row">
                <div>
                  <div className="l-ia-row-name">GLM-4V (ZhipuAI)</div>
                  <div className="l-ia-row-model">glm-4v</div>
                </div>
                <span className="l-ia-badge l-ia-badge-free">Según tarifa</span>
              </div>
              <div className="l-ia-row">
                <div>
                  <div className="l-ia-row-name">Cualquier compatible con OpenAI</div>
                  <div className="l-ia-row-model">OpenAI, Azure, OpenRouter, Together, Fireworks, Ollama local…</div>
                </div>
              </div>
            </div>

            <div className="l-ia-card">
              <h3>Texto — extractos y similares</h3>
              <p className="l-ia-caption">Interpreta datos en formato texto, como extractos bancarios.</p>
              <div className="l-ia-row">
                <div>
                  <div className="l-ia-row-name">Groq</div>
                  <div className="l-ia-row-model">Llama 3.3 70B — llama-3.3-70b-versatile</div>
                </div>
                <span className="l-ia-badge l-ia-badge-default">Por defecto</span>
              </div>
              <div className="l-ia-row">
                <div>
                  <div className="l-ia-row-name">Cualquier compatible con OpenAI</div>
                  <div className="l-ia-row-model">El proveedor y modelo que tú indiques</div>
                </div>
              </div>
            </div>
          </div>

          <div className="l-ia-grid l-ia-grid-even">
            <div className="l-ia-card">
              <h3>Cómo se elige el modelo</h3>
              <p className="l-ia-caption">Sin tocar ningún fichero de configuración ni recompilar nada.</p>
              <div className="l-ia-steps">
                <div className="l-ia-step">
                  <span className="l-num">1</span>
                  <p>
                    Eliges el proveedor desde <b>Ajustes</b> (o escribes uno &quot;custom&quot;).
                  </p>
                </div>
                <div className="l-ia-step">
                  <span className="l-num">2</span>
                  <p>Pegas tu API key.</p>
                </div>
                <div className="l-ia-step">
                  <span className="l-num">3</span>
                  <p>Opcionalmente sobreescribes modelo o endpoint — en blanco, se usan los valores por defecto.</p>
                </div>
                <div className="l-ia-step">
                  <span className="l-num">4</span>
                  <p>
                    Botón <b>Probar conexión</b> antes de guardar.
                  </p>
                </div>
              </div>
            </div>

            <div className="l-beta-card">
              <div className="l-beta-card-head">
                <h3>Modelos vía CLI (Claude Code, Codex…)</h3>
              </div>
              <p>
                Pensado para quien ya tiene suscripción a una CLI de IA (coste marginal cero). El catálogo
                incluye <strong>&quot;Claude Code CLI&quot;</strong> y <strong>&quot;Codex CLI&quot;</strong>,
                que ejecutan el comando <code>claude</code>/<code>codex</code> ya instalado en tu máquina.
              </p>
              <p>
                El análisis real de un ticket o un extracto bancario con estas CLI ya funciona — no es solo
                &quot;probar conexión&quot;, procesan tus datos de verdad, igual que Groq/GLM-4V/OpenAI-compatible.
              </p>
            </div>
          </div>
        </div>
      </section>

      {/* ===== MCP ===== */}
      <section id="mcp" className="l-section l-section-alt">
        <div className="l-wrap">
          <div className="l-section-head center">
            <span className="l-kicker">MCP</span>
            <h2 className="l-section-title l-section-title--sub">Deja que tu IA te ayude a ordenar tu vida</h2>
            <p className="l-section-sub">
              Cada miembro puede conectar su propio asistente de IA (Claude o cualquier cliente MCP
              estándar) directamente contra su instancia — con permisos reales, no una demo. El asistente
              puede consultar tickets, gastos, informes y catálogos, y también crear o modificar gastos por
              ti, con tu voz o tu texto, sin abrir el navegador.
            </p>
          </div>

          <div className="l-ia-grid l-ia-grid-even">
            <div className="l-ia-card">
              <h3>Cómo se activa</h3>
              <p className="l-ia-caption">Por miembro, nunca para toda la instancia de golpe.</p>
              <div className="l-ia-steps">
                <div className="l-ia-step">
                  <span className="l-num">1</span>
                  <p>
                    Activas &quot;MCP activado&quot; para ese miembro desde <b>Ajustes → Miembros</b>,
                    indicando su email.
                  </p>
                </div>
                <div className="l-ia-step">
                  <span className="l-num">2</span>
                  <p>El miembro vincula su cuenta con sus credenciales locales, una sola vez.</p>
                </div>
                <div className="l-ia-step">
                  <span className="l-num">3</span>
                  <p>
                    Añade la URL de su instancia como servidor MCP en Claude (o el cliente que use) — el
                    resto del login lo gestiona el propio protocolo.
                  </p>
                </div>
                <div className="l-ia-step">
                  <span className="l-num">4</span>
                  <p>Desactivarlo bloquea el acceso al instante, sin borrar nada ni repetir la vinculación.</p>
                </div>
              </div>
            </div>

            <div className="l-ia-card">
              <h3>Qué puede hacer</h3>
              <p className="l-ia-caption">Prácticamente todo lo que ya hace el backoffice web.</p>
              <div className="l-ia-row">
                <div>
                  <div className="l-ia-row-name">~106 herramientas</div>
                  <div className="l-ia-row-model">
                    Tickets, repartos, catálogo, proveedores, bancos, gastos periódicos, informes,
                    miembros, backups, ajustes…
                  </div>
                </div>
              </div>
              <div className="l-ia-row">
                <div>
                  <div className="l-ia-row-name">Aislamiento entre instancias</div>
                  <div className="l-ia-row-model">
                    Un mismo asistente vinculado a tu instancia no puede tocar la de otra familia, aunque
                    use el mismo cliente MCP.
                  </div>
                </div>
              </div>
              <div className="l-ia-row">
                <div>
                  <div className="l-ia-row-name">Nunca vía IA</div>
                  <div className="l-ia-row-model">
                    El aprendizaje de formatos bancarios propietarios queda fuera del catálogo MCP a
                    propósito.
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* ===== Extractos bancarios ===== */}
      <section id="bancos" className="l-section">
        <div className="l-wrap">
          <div className="l-section-head center">
            <span className="l-kicker">Extractos bancarios</span>
            <h2 className="l-section-title l-section-title--sub">No des de alta cada movimiento a mano</h2>
            <p className="l-section-sub">
              Subes el extracto una vez y el agente convierte cada línea en un gasto o ingreso, ya repartido
              entre los miembros de la cuenta.
            </p>
          </div>

          <div className="l-steps" style={{ maxWidth: 760, margin: '0 auto' }}>
            <div className="l-step">
              <span className="l-step-num">1</span>
              <div className="l-step-body">
                <h3>Da de alta un banco y una cuenta</h3>
                <p>Una sola vez — indicando qué miembros de la familia la comparten.</p>
              </div>
            </div>
            <div className="l-step">
              <span className="l-step-num">2</span>
              <div className="l-step-body">
                <h3>Sube el extracto (CSV)</h3>
                <p>
                  Formato exacto: <code>fecha,descripcion,importe[,saldo]</code> — primera fila de cabecera,
                  importe negativo = gasto, positivo = ingreso. Una fila incompleta o con importe no numérico
                  rechaza el lote entero, para no importar datos a medias.
                </p>
              </div>
            </div>
            <div className="l-step">
              <span className="l-step-num">3</span>
              <div className="l-step-body">
                <h3>Revisión con detección de duplicados</h3>
                <p>
                  El agente marca automáticamente como duplicado cualquier movimiento que coincida en fecha,
                  descripción e importe con uno ya importado antes.
                </p>
              </div>
            </div>
            <div className="l-step">
              <span className="l-step-num">4</span>
              <div className="l-step-body">
                <h3>Confirmas y se generan los tickets</h3>
                <p>
                  Negativos → <b>Gasto</b> repartido a partes iguales. Positivos → <b>Ingreso</b> al 100% de
                  quien subió el extracto (o repartido si ya no es miembro). Aparecen como cualquier otro
                  ticket: editable, en informes.
                </p>
              </div>
            </div>
          </div>

          <div className="l-callout l-warn" style={{ maxWidth: 760, marginLeft: 'auto', marginRight: 'auto' }}>
            <WarnIcon />
            <span>
              Si tu extracto no coincide con este formato, el agente puede <b>aprender su formato con IA</b> la
              primera vez que lo subes — una sola vez por banco, sin convertirlo a mano. Los extractos
              siguientes de ese banco se parsean sin volver a llamar a la IA. PDF todavía no está soportado:
              tiene que ser texto (CSV o similar).
            </span>
          </div>
        </div>
      </section>

      {/* ===== Cómo funciona ===== */}
      <section id="como-funciona" className="l-section l-section-alt">
        <div className="l-wrap">
          <div className="l-section-head center">
            <span className="l-kicker">Arquitectura, sin jerga</span>
            <h2 className="l-section-title l-section-title--sub">Dos piezas, una conexión saliente</h2>
          </div>
          <div className="l-bento l-ia-grid-even">
            <div className="l-bento-group">
              <div className="l-bento-group-head">
                <span className="l-bento-group-icon">
                  <svg viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                    <rect x="2" y="4" width="20" height="14" rx="2" />
                    <path d="M8 21h8M12 18v3" />
                  </svg>
                </span>
                <h3>1. El agente</h3>
              </div>
              <p style={{ fontSize: 14.5, lineHeight: 1.7, color: 'var(--ink-2)', margin: 0 }}>
                Un único programa que instalas en tu ordenador (Windows, Linux o macOS). Aquí vive todo: tu
                base de datos, tus tickets, tus fotos, tus copias de seguridad. No necesita instalar nada más
                — ni una base de datos aparte, ni Docker — es un solo fichero.
              </p>
            </div>
            <div className="l-bento-group">
              <div className="l-bento-group-head">
                <span className="l-bento-group-icon">
                  <svg viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                    <rect x="4" y="2" width="16" height="20" rx="3" />
                    <path d="M9 6h6" />
                  </svg>
                </span>
                <h3>2. El portal</h3>
              </div>
              <p style={{ fontSize: 14.5, lineHeight: 1.7, color: 'var(--ink-2)', margin: 0 }}>
                Esta misma página web — solo hace de puente. Tu navegador y tu agente hablan directamente
                entre sí, cifrado de extremo a extremo, a través del portal. El portal nunca ve tus datos en
                claro, ni los guarda.
              </p>
            </div>
          </div>
          <p className="l-flow-caption" style={{ marginTop: 32 }}>
            El agente se conecta al portal por su cuenta en cuanto arranca (conexión saliente) — no hace falta
            abrir puertos en tu router ni configurar nada en tu red.
          </p>
        </div>
      </section>

      {/* ===== Descargar ===== */}
      <section id="descargar" className="l-section">
        <div className="l-wrap">
          <div className="l-download-card">
            {state.status === 'ready' && state.info && (
              <span className="l-download-version">v{state.info.version} · última versión publicada</span>
            )}
            <h2>Descarga el agente</h2>
            <p className="l-section-sub">Un solo binario, sin instalador pesado ni dependencias que instalar.</p>

            {state.status === 'loading' && <p className="l-download-state">Cargando…</p>}

            {state.status === 'error' && (
              <p className="l-download-state">
                No se ha podido comprobar la versión publicada ahora mismo. Recarga la página en unos segundos.
              </p>
            )}

            {state.status === 'ready' && !state.info && (
              <p className="l-download-state">Todavía no se ha publicado ninguna versión del agente.</p>
            )}

            {state.status === 'ready' && state.info && (
              <div className="l-platform-grid">
                {PLATFORM_LABELS.filter(({ key }) => state.info!.downloads[key]).map(({ key, label, icon }) => (
                  <a key={key} className="l-platform-btn" href={state.info!.downloads[key]} download>
                    <PlatformIcon kind={icon} />
                    {label}
                  </a>
                ))}
              </div>
            )}
          </div>
        </div>
      </section>

      {/* ===== Instalación ===== */}
      <section id="instalacion" className="l-section l-section-alt">
        <div className="l-wrap">
          <div className="l-section-head center">
            <span className="l-kicker">Instalación</span>
            <h2 className="l-section-title l-section-title--sub">Ejecuta directamente o instala como servicio</h2>
            <p className="l-section-sub">
              Prueba con la ejecución directa; para uso diario, instala como servicio del sistema — arranca
              solo y se recupera ante un fallo.
            </p>
          </div>

          <div className="l-install-tabs">
            <input type="radio" name="l-install-tab" id="l-tab-win" defaultChecked />
            <input type="radio" name="l-install-tab" id="l-tab-linux" />
            <input type="radio" name="l-install-tab" id="l-tab-mac" />
            <input type="radio" name="l-install-tab" id="l-tab-manual" />
            <div className="l-install-tab-heads">
              <label htmlFor="l-tab-win">Windows</label>
              <label htmlFor="l-tab-linux">Linux</label>
              <label htmlFor="l-tab-mac">macOS</label>
              <label htmlFor="l-tab-manual">Sin instalar</label>
            </div>
            <div className="l-install-tab-panels">
              <div className="l-install-tab-panel l-panel-win">
                <div className="l-code-block">
                  <span className="l-cm"># 1. Descarga el agente y los scripts de servicio en la misma carpeta</span>
                  {'\n'}Invoke-WebRequest {origin}/downloads/gastos-agent-windows-x86_64.exe -OutFile gastos-agent-windows-x86_64.exe
                  {'\n'}Invoke-WebRequest {origin}/downloads/install-service.ps1 -OutFile install-service.ps1
                  {'\n'}Invoke-WebRequest {origin}/downloads/uninstall-service.ps1 -OutFile uninstall-service.ps1
                  {'\n\n'}
                  <span className="l-cm"># 2. Como Administrador, con NSSM instalado (nssm.cc) y en el PATH</span>
                  {'\n'}.<span className="l-fl">\install-service.ps1</span> -ControlPlaneUrl &quot;wss://
                  &lt;tu-portal&gt;/agent-connect&quot;
                  {'\n\n'}
                  <span className="l-cm"># Para desinstalar:</span>
                  {'\n'}.<span className="l-fl">\uninstall-service.ps1</span>
                </div>
                <div className="l-install-downloads">
                  <a href={`${origin}/downloads/install-service.ps1`} download>⬇ install-service.ps1</a>
                  <a href={`${origin}/downloads/uninstall-service.ps1`} download>⬇ uninstall-service.ps1</a>
                </div>
                <div className="l-install-meta">
                  <span>
                    Datos en <code>%ProgramData%\GastosFamiliaresAgent</code>
                  </span>
                  <span>
                    Logs en <code>...\logs\stdout.log</code> / <code>stderr.log</code> (rotan a 10 MB)
                  </span>
                </div>
              </div>
              <div className="l-install-tab-panel l-panel-linux">
                <div className="l-code-block">
                  <span className="l-cm"># 1. Descarga el agente, el script y la plantilla del servicio en la misma carpeta</span>
                  {'\n'}curl -LO {origin}/downloads/gastos-agent-linux-x86_64
                  {'\n'}curl -LO {origin}/downloads/install-systemd.sh
                  {'\n'}curl -LO {origin}/downloads/uninstall-systemd.sh
                  {'\n'}curl -LO {origin}/downloads/gastos-agent.service
                  {'\n'}chmod +x install-systemd.sh uninstall-systemd.sh
                  {'\n\n'}
                  <span className="l-cm"># 2. Instala el servicio</span>
                  {'\n'}
                  <span className="l-fl">sudo</span> ./install-systemd.sh --control-plane wss://&lt;tu-portal&gt;
                  /agent-connect
                  {'\n\n'}
                  <span className="l-fl">sudo</span> ./uninstall-systemd.sh <span className="l-cm">
                    # para desinstalar
                  </span>
                </div>
                <div className="l-install-downloads">
                  <a href={`${origin}/downloads/install-systemd.sh`} download>⬇ install-systemd.sh</a>
                  <a href={`${origin}/downloads/uninstall-systemd.sh`} download>⬇ uninstall-systemd.sh</a>
                  <a href={`${origin}/downloads/gastos-agent.service`} download>⬇ gastos-agent.service</a>
                </div>
                <div className="l-install-meta">
                  <span>
                    Corre con un usuario de servicio dedicado sin privilegios (<code>gastos-agent</code>)
                  </span>
                  <span>
                    Datos en <code>/var/lib/gastos-agent</code> · Logs: <code>journalctl -u gastos-agent -f</code>
                  </span>
                </div>
              </div>
              <div className="l-install-tab-panel l-panel-mac">
                <div className="l-code-block">
                  <span className="l-cm"># 1. Descarga el agente, el script y la plantilla del servicio en la misma carpeta</span>
                  {'\n'}curl -LO {origin}/downloads/gastos-agent-macos-aarch64
                  {'\n'}curl -LO {origin}/downloads/install-launchd.sh
                  {'\n'}curl -LO {origin}/downloads/uninstall-launchd.sh
                  {'\n'}curl -LO {origin}/downloads/com.gastosfamiliares.agent.plist
                  {'\n'}chmod +x install-launchd.sh uninstall-launchd.sh
                  {'\n\n'}
                  <span className="l-cm"># 2. Instala el servicio</span>
                  {'\n'}
                  <span className="l-fl">sudo</span> ./install-launchd.sh --control-plane wss://&lt;tu-portal&gt;
                  /agent-connect
                  {'\n\n'}
                  <span className="l-fl">sudo</span> ./uninstall-launchd.sh <span className="l-cm">
                    # para desinstalar
                  </span>
                </div>
                <div className="l-install-downloads">
                  <a href={`${origin}/downloads/install-launchd.sh`} download>⬇ install-launchd.sh</a>
                  <a href={`${origin}/downloads/uninstall-launchd.sh`} download>⬇ uninstall-launchd.sh</a>
                  <a href={`${origin}/downloads/com.gastosfamiliares.agent.plist`} download>⬇ com.gastosfamiliares.agent.plist</a>
                </div>
                <div className="l-install-meta">
                  <span>Se instala como demonio del sistema (arranca sin sesión de usuario iniciada)</span>
                  <span>
                    Datos en <code>/usr/local/var/gastos-agent</code>
                  </span>
                </div>
              </div>
              <div className="l-install-tab-panel l-panel-manual">
                <div className="l-code-block">gastos-agent</div>
                <div className="l-install-meta">
                  <span>Sin argumentos se conecta a este portal por defecto — solo hace falta <code>--control-plane wss://&lt;tu-portal&gt;/agent-connect</code> para autoalojar uno propio.</span>
                  <span>Válido para probarlo, pero se detiene si cierras la terminal o reinicias el ordenador.</span>
                  <span>Para uso diario, instala el servicio en la pestaña de tu plataforma.</span>
                </div>
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* ===== Tus datos ===== */}
      <section id="datos" className="l-section">
        <div className="l-wrap">
          <div className="l-section-head center">
            <span className="l-kicker">Dónde están tus datos</span>
            <h2 className="l-section-title l-section-title--sub">Todo en una carpeta, en tu ordenador</h2>
            <p className="l-section-sub">
              Tu base de datos, tu identidad y tus copias de seguridad viven en una única carpeta. Nunca sale
              de ahí salvo que actives la copia a Telegram.
            </p>
          </div>
          <div className="l-table-card">
            <table>
              <thead>
                <tr>
                  <th>Plataforma</th>
                  <th>Carpeta por defecto</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td>
                    <b>Windows (servicio)</b>
                  </td>
                  <td>
                    <code>%ProgramData%\GastosFamiliaresAgent</code>
                  </td>
                </tr>
                <tr>
                  <td>
                    <b>Windows (ejecución manual)</b>
                  </td>
                  <td>
                    <code>.\data</code> (junto al ejecutable, o con <code>--data-dir</code>)
                  </td>
                </tr>
                <tr>
                  <td>
                    <b>Linux</b>
                  </td>
                  <td>
                    <code>/var/lib/gastos-agent</code>
                  </td>
                </tr>
                <tr>
                  <td>
                    <b>macOS</b>
                  </td>
                  <td>
                    <code>/usr/local/var/gastos-agent</code>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
          <div className="l-bento l-bento-4" style={{ marginTop: 20 }}>
            {[
              ['gastos-agent.sqlite', 'Toda tu base de datos: tickets, cuentas, miembros, ajustes.'],
              ['identity.key', 'Identidad criptográfica del agente — no la copies ni la compartas.'],
              ['session.key', 'Secreto local de sesión.'],
              ['logs/', 'Registro de actividad, útil para diagnosticar problemas.'],
            ].map(([name, desc]) => (
              <div className="l-bento-group" style={{ padding: 22 }} key={name}>
                <h3 style={{ fontSize: 14.5, marginBottom: 6, fontFamily: 'var(--font-mono)' }}>{name}</h3>
                <p style={{ fontSize: 12.5, color: 'var(--ink-3)', margin: 0, lineHeight: 1.5 }}>{desc}</p>
              </div>
            ))}
          </div>
          <p className="l-flow-caption" style={{ marginTop: 24 }}>
            Copia de seguridad de verdad: si cambias de ordenador, basta con copiar esta carpeta entera al
            nuevo equipo antes del primer arranque del agente ahí.
          </p>
        </div>
      </section>

      {/* ===== Configuración inicial ===== */}
      <section id="config" className="l-section l-section-alt">
        <div className="l-wrap">
          <div className="l-section-head center">
            <span className="l-kicker">Primeros pasos</span>
            <h2 className="l-section-title l-section-title--sub">Configuración inicial</h2>
          </div>
          <div className="l-steps" style={{ maxWidth: 760, margin: '0 auto' }}>
            <div className="l-step">
              <span className="l-step-num">1</span>
              <div className="l-step-body">
                <h3>Descarga y ejecuta el agente</h3>
                <p>Para tu plataforma, sección de arriba.</p>
              </div>
            </div>
            <div className="l-step">
              <span className="l-step-num">2</span>
              <div className="l-step-body">
                <h3>Indica la dirección de este portal</h3>
                <p>
                  La primera vez te la pedirá — usa esta misma URL cambiando <code>https://</code> por{' '}
                  <code>wss://</code> y añadiendo <code>/agent-connect</code>. Por ejemplo:{' '}
                  <code>wss://{origin.replace(/^https?:\/\//, '')}/agent-connect</code>.
                </p>
              </div>
            </div>
            <div className="l-step">
              <span className="l-step-num">3</span>
              <div className="l-step-body">
                <h3>Cambia la contraseña de admin</h3>
                <p>
                  El primer arranque crea un usuario <b>admin</b> con contraseña por defecto{' '}
                  <code>admin123</code> — cámbiala nada más entrar, desde Ajustes → Miembros.
                </p>
              </div>
            </div>
            <div className="l-step">
              <span className="l-step-num">4</span>
              <div className="l-step-body">
                <h3>Guarda tu código de instancia</h3>
                <p>
                  El agente muestra un código (p. ej. <code>ABCD-1234</code>) en su log — es tu identificador
                  único. Entra en <code>{origin}/&lt;tu-código&gt;/login</code> para acceder desde cualquier
                  navegador.
                </p>
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* ===== Parámetros ===== */}
      <section id="parametros" className="l-section">
        <div className="l-wrap">
          <div className="l-section-head center">
            <span className="l-kicker">Línea de comandos</span>
            <h2 className="l-section-title l-section-title--sub">Parámetros del agente</h2>
          </div>
          <div className="l-table-card">
            <table>
              <thead>
                <tr>
                  <th>Parámetro</th>
                  <th>Obligatorio</th>
                  <th>Por defecto</th>
                  <th>Qué hace</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td className="l-mono">--control-plane</td>
                  <td>No</td>
                  <td className="l-mono">este portal</td>
                  <td>URL del portal al que se conecta el agente — solo hace falta indicarla para autoalojar un control plane propio.</td>
                </tr>
                <tr>
                  <td className="l-mono">--data-dir</td>
                  <td>No</td>
                  <td className="l-mono">./data</td>
                  <td>Carpeta de datos. Cambiarla permite tener varias instancias independientes.</td>
                </tr>
                <tr>
                  <td className="l-mono">--initial-admin-password</td>
                  <td>No</td>
                  <td className="l-mono">admin123</td>
                  <td>Contraseña inicial de admin — solo si la carpeta de datos está vacía.</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </section>

      {/* ===== Varias instancias ===== */}
      <section id="instancias" className="l-section l-section-alt">
        <div className="l-wrap" style={{ maxWidth: 840 }}>
          <div className="l-section-head center" style={{ maxWidth: 'none' }}>
            <span className="l-kicker">Multi-familia</span>
            <h2 className="l-section-title l-section-title--sub">Varias instancias en la misma máquina</h2>
            <p className="l-section-sub">
              Puedes correr más de un agente en el mismo ordenador — por ejemplo, uno para tu familia y otro
              para gestionar otra contabilidad. Cada instancia es completamente independiente.
            </p>
          </div>
          <div className="l-code-block">
            gastos-agent --control-plane wss://&lt;portal&gt;/agent-connect --data-dir ./data-familia1
            {'\n'}gastos-agent --control-plane wss://&lt;portal&gt;/agent-connect --data-dir ./data-familia2
          </div>
          <div className="l-callout l-warn">
            <WarnIcon />
            <span>
              <b>Límite conocido en Windows:</b> el script de instalación como servicio siempre usa el mismo
              nombre (<code>GastosFamiliaresAgent</code>) — una segunda instancia lo sobrescribiría. Mientras
              no tenga su propio <code>-ServiceName</code>, regístrala tú mismo con NSSM y otro nombre. En
              Linux/macOS no hay esta limitación.
            </span>
          </div>
        </div>
      </section>

      {/* ===== Copias de seguridad ===== */}
      <section id="backups" className="l-section">
        <div className="l-wrap">
          <div className="l-section-head center">
            <span className="l-kicker">Copias de seguridad y seguridad</span>
            <h2 className="l-section-title l-section-title--sub">Tus datos, respaldados y cifrados</h2>
          </div>
          <div className="l-bento" style={{ gridTemplateColumns: '1fr', maxWidth: 560, margin: '0 auto' }}>
            <div className="l-bento-group">
              <ul className="l-feat-list">
                <li>
                  <CheckIcon />
                  <span>
                    <b>Copia diaria automática</b>, guardada localmente con retención configurable.
                  </span>
                </li>
                <li>
                  <CheckIcon />
                  <span>
                    <b>Restaurar desde Telegram</b> — envía al bot un <code>backup_*.zip</code> por chat.
                  </span>
                </li>
                <li>
                  <CheckIcon />
                  <span>
                    <b>Subida automática a Telegram</b> — cada copia diaria se envía sola al canal que indiques
                    (<code>Backup:TelegramChannelId</code>), además de guardarse en local.
                  </span>
                </li>
                <li>
                  <CheckIcon />
                  <span>
                    <b>Cifrado de extremo a extremo</b> — ni el portal puede leer el contenido, solo transporta
                    bytes.
                  </span>
                </li>
                <li>
                  <CheckIcon />
                  <span>
                    <b>Autenticación por clave criptográfica</b> — nadie puede hacerse pasar por tu agente sin{' '}
                    <code>identity.key</code>.
                  </span>
                </li>
              </ul>
            </div>
          </div>
        </div>
      </section>

      {/* ===== FAQ ===== */}
      <section id="faq" className="l-section l-section-alt">
        <div className="l-wrap" style={{ maxWidth: 800 }}>
          <div className="l-section-head center" style={{ maxWidth: 'none' }}>
            <span className="l-kicker">Preguntas frecuentes</span>
            <h2 className="l-section-title l-section-title--sub">Todo lo que sueles preguntar</h2>
          </div>
          <div className="l-faq-list">
            {FAQ_ITEMS.map((item, i) => (
              <details className="l-faq-item" open={i === 0} key={item.q}>
                <summary>
                  {item.q}
                  <svg className="l-chev" viewBox="0 0 24 24" fill="none" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                    <path d="M6 9l6 6 6-6" />
                  </svg>
                </summary>
                <p>{item.a}</p>
              </details>
            ))}
          </div>
        </div>
      </section>

      {/* ===== Roadmap / transparencia ===== */}
      <section id="roadmap" className="l-section l-roadmap-section">
        <div className="l-wrap">
          <div className="l-section-head center">
            <span className="l-kicker">Por qué puedes confiar en esta página</span>
            <h2 className="l-section-title">Qué no está implementado todavía</h2>
            <p className="l-section-sub">
              Cualquier producto puede prometer que lo hace todo. Esta sección es la prueba de que esta
              página no lo hace: te contamos exactamente lo que falta, sin adornarlo, para que nadie se
              lleve una sorpresa.
            </p>
          </div>
          <div className="l-roadmap-grid">
            {ROADMAP_ITEMS.map((item) => (
              <div className={`l-roadmap-card${item.span2 ? ' l-span2' : ''}`} key={item.title}>
                <h3>{item.title}</h3>
                <p>{item.text}</p>
              </div>
            ))}
          </div>
        </div>
      </section>

      </main>

      {/* ===== Footer ===== */}
      <footer className="l-footer">
        <div className="l-wrap">
          {/* Mapa del sitio: aquí viven las 14 anclas que antes competían con el hero en una
              barra de navegación de peso idéntico (ver diagnóstico de T04) — el contenido sigue
              siendo accesible, solo deja de competir por atención. */}
          <nav className="l-footer-sitemap" aria-label="Mapa del sitio">
            <a href="#pilares">Lo esencial</a>
            <a href="#que-es">Qué es</a>
            <a href="#ia">Modelos de IA</a>
            <a href="#mcp">MCP</a>
            <a href="#bancos">Extractos bancarios</a>
            <a href="#como-funciona">Cómo funciona</a>
            <a href="#descargar">Descargar</a>
            <a href="#instalacion">Instalación</a>
            <a href="#datos">Tus datos</a>
            <a href="#config">Configuración</a>
            <a href="#parametros">Parámetros</a>
            <a href="#instancias">Varias instancias</a>
            <a href="#backups">Copias de seguridad</a>
            <a href="#faq">FAQ</a>
            <a href="#roadmap">Qué falta</a>
          </nav>
        </div>
        <div className="l-wrap l-footer-inner">
          <div className="l-footer-brand">
            <span className="l-brand-mark" style={{ width: 22, height: 22 }}>
              <svg viewBox="0 0 24 24" fill="none" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round">
                <path d="M3 10l9-6 9 6" />
                <path d="M5 9v10h14V9" />
              </svg>
            </span>
            Gastos Familiares
          </div>
          <div className="l-footer-links">
            <a href="#descargar">Descargar</a>
          </div>
          {state.status === 'ready' && state.info && <div className="l-footer-meta">portal/agente v{state.info.version}</div>}
        </div>
      </footer>
    </div>
  );
}
