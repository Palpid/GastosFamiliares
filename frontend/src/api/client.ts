import type {
  LoginRequest,
  LoginResponse,
  CurrentUserResponse,
  CategoryResponse,
  CreateCategoryRequest,
  UpdateCategoryRequest,
  ProviderResponse,
  CreateProviderRequest,
  UpdateProviderRequest,
  LocationResponse,
  CreateLocationRequest,
  UpdateLocationRequest,
  GenericArticleResponse,
  CreateGenericArticleRequest,
  UpdateGenericArticleRequest,
  EquivalenceResponse,
  CreateEquivalenceRequest,
  MemberResponse,
  CreateMemberRequest,
  UpdateMemberRequest,
  SetPasswordRequest,
  LinkKeycloakRequest,
  TicketResponse,
  TicketDetailResponse,
  CreateManualExpenseRequest,
  StatusTransitionRequest,
  TicketFilterParams,
  SaveTicketReviewRequest,
  NormalizeRequest,
  NormalizeResponse,
  PeriodicExpenseResponse,
  CreatePeriodicExpenseRequest,
  UpdatePeriodicExpenseRequest,
  DashboardSummaryResponse,
  ReportType,
  ReportFilterParams,
  ReportResponse,
  RecurringExpenseProposal,
  ArticlePriceEvolution,
  ArticleSpendDecomposition,
  CategorySpendDecomposition,
  PriceIndexSettings,
  PersonalPriceIndex,
  EstablishmentPriceComparison,
  SettingsResponse,
  UpdateSettingsRequest,
  BackupListResponse,
  BackupSettingsDto,
  BackupStatusResponse,
  SeedStatusResponse,
  SeedLoadResponse,
  SeedResetResponse,
  UpdateBackupSettingsRequest,
  TriggerBackupResponse,
  BankResponse,
  CreateBankRequest,
  UpdateBankRequest,
  BankAccountResponse,
  CreateBankAccountRequest,
  UpdateBankAccountRequest,
  UpdateBankAccountMembersRequest,
  BankAccountBalanceResponse,
  BankStatementImportResponse,
  BankStatementRecordResponse,
  ImportReviewResponse,
  ConfirmImportRequest,
  ConfirmImportResponse,
  ServiceCatalogEntry,
  VersionInfo,
  McpPrompt,
  PromptInput,
} from './types';

const TOKEN_KEY = 'gf_token';

function getToken(): string | null {
  return localStorage.getItem(TOKEN_KEY);
}

export function setToken(token: string): void {
  localStorage.setItem(TOKEN_KEY, token);
}

export function clearToken(): void {
  localStorage.removeItem(TOKEN_KEY);
}

// --- Modo remoto (specs/017-remote-local-agent / specs/018-agent-ticket-lifecycle) -------------
//
// La app sirve tanto el modo self-hosted (`/dashboard`, `/tickets`, ...) como el modo remoto, en
// el que el propio Worker de Cloudflare la sirve bajo `/<InstanceId>/dashboard`,
// `/<InstanceId>/tickets`, ... (InstanceId = Base32 Crockford `XXXX-XXXX`,
// `agent/src/identity/instance_id.rs`). Detectar el `InstanceId` de la URL es lo único que decide
// qué canal usa cada llamada — sin él, todo sigue exactamente igual que antes de specs/017.

const INSTANCE_ID_PATTERN = /^\/([0-9A-Z]{4}-[0-9A-Z]{4})(\/|$)/i;

/** `InstanceId` de la URL actual, o `null` en modo self-hosted. */
export function getInstanceId(): string | null {
  const match = window.location.pathname.match(INSTANCE_ID_PATTERN);
  return match ? match[1].toUpperCase() : null;
}

function remoteTokenKey(instanceId: string): string {
  // Con nombre por instancia: varias instancias remotas pueden convivir en el mismo navegador
  // (pestañas distintas) sin pisarse el token de sesión.
  return `gf_remote_token_${instanceId}`;
}

export function setRemoteToken(instanceId: string, token: string): void {
  localStorage.setItem(remoteTokenKey(instanceId), token);
}

function getRemoteToken(instanceId: string): string | null {
  return localStorage.getItem(remoteTokenKey(instanceId));
}

export function clearRemoteToken(instanceId: string): void {
  localStorage.removeItem(remoteTokenKey(instanceId));
}

export function isAuthenticated(): boolean {
  const instanceId = getInstanceId();
  return instanceId ? !!getRemoteToken(instanceId) : !!getToken();
}

// specs/033-agent-release-distribution: `/version.json` es un activo estático en la raíz del
// sitio del Worker (contracts/version-manifest.md), no un endpoint versionado bajo
// `/<InstanceId>/api/`. "Todavía no se ha publicado ninguna versión" (FR-011) se detecta como
// `null`, nunca lanzando — pero OJO: `wrangler.toml` sirve el sitio con
// `not_found_handling = "single-page-application"`, así que un `/version.json` inexistente NO
// responde `404` — cae al fallback del SPA y devuelve `200` con el `index.html` de siempre (bug
// real encontrado probando esto en local con `wrangler dev`). Por eso el criterio real es el
// `Content-Type` de la respuesta, no el status code: solo un `application/json` genuino se trata
// como manifiesto real; cualquier otra cosa (incluido ese `200` con HTML) es "sin versión
// publicada". Un `404` explícito también se cubre por si el modo de assets cambiara en el futuro.
export async function getVersionInfo(): Promise<VersionInfo | null> {
  const response = await fetch('/version.json');
  if (response.status === 404) {
    return null;
  }
  if (!response.ok) {
    throw new Error(`No se pudo obtener la versión publicada (HTTP ${response.status})`);
  }
  const contentType = response.headers.get('content-type') ?? '';
  if (!contentType.includes('application/json')) {
    return null;
  }
  return (await response.json()) as VersionInfo;
}

// Un único `SecureChannel` por `InstanceId`, reutilizado durante toda la sesión de navegador —
// igual que documenta la clase (`secureChannel.ts`): la clave de sesión se negocia una vez, no en
// cada operación. Import dinámico deliberado (igual que ya hacía `remoteAuth.login`): evita cargar
// las primitivas criptográficas `@noble/*` en el modo self-hosted, que no las necesita.
let cachedChannelInstanceId: string | null = null;
let cachedChannelPromise: Promise<import('./secureChannel').SecureChannel> | null = null;

async function getRemoteChannel(instanceId: string) {
  const { SecureChannel } = await import('./secureChannel');
  if (cachedChannelInstanceId !== instanceId || !cachedChannelPromise) {
    cachedChannelPromise = SecureChannel.establish(instanceId);
    cachedChannelInstanceId = instanceId;
  }
  return cachedChannelPromise;
}

/** Ejecuta una operación de negocio contra el agente remoto, con el mismo manejo de sesión
 * caducada/ausente que `request()` tiene para el modo self-hosted (401 → limpiar token y
 * redirigir a login). */
async function remoteRequest<T>(
  instanceId: string,
  method: string,
  path: string,
  body?: Record<string, unknown>,
): Promise<T> {
  const token = getRemoteToken(instanceId);
  if (!token) {
    window.location.href = `/${instanceId}/login`;
    throw new Error('No autenticado');
  }

  const { SecureChannelError } = await import('./secureChannel');
  const channel = await getRemoteChannel(instanceId);
  try {
    return await channel.request<T>(method, path, { ...(body ?? {}), token });
  } catch (err) {
    if (err instanceof SecureChannelError && err.status === 401) {
      clearRemoteToken(instanceId);
      window.location.href = `/${instanceId}/login`;
    }
    throw err;
  }
}

/** Longitud máxima de un mensaje de error de API mostrado en la UI (toast/banner). Protege
 * contra respuestas RFC 7807 (`problem+json`) del backend cuyo `detail`/`title` termine
 * conteniendo un volcado interno largo (stack trace, SQL, payload) en vez de un mensaje
 * breve pensado para el usuario. */
const MAX_API_ERROR_MESSAGE_LENGTH = 300;

/** Normaliza un campo `detail`/`title` de un `problem+json` antes de mostrarlo en la UI.
 *
 * T08 (odd/tasks/050-frontend-responsive-repair.md): el backend (agente Rust, RFC 7807)
 * puede en teoría poner cualquier texto en `detail`/`title`. No se detectó ningún punto en
 * el frontend que renderice este mensaje como HTML (`dangerouslySetInnerHTML` o similar —
 * grep de todo `frontend/src` sin resultados), así que el riesgo real es solo fuga de
 * información interna en el mensaje de texto plano, no XSS. Se decidió NO ocultar el
 * mensaje del backend detrás de un genérico fijo, porque hoy esos mensajes ya son útiles y
 * esperados (p.ej. "El ticket ya fue validado", "Email duplicado") y sustituirlos rompería
 * la experiencia de error actual sin necesidad. En su lugar se aplica una sanitización
 * proporcional: colapsar salto de línea/tabulaciones (evita que un bloque multilínea
 * deforme un toast de una sola línea) y truncar a `MAX_API_ERROR_MESSAGE_LENGTH` (evita que
 * un volcado largo no pensado para el usuario final llene la UI). El valor original
 * completo, sin truncar, se loguea siempre a la consola del navegador para debug. */
function sanitizeApiErrorText(value: unknown): string | null {
  if (typeof value !== 'string') {
    return null;
  }
  const collapsed = value.replace(/[\r\n\t]+/g, ' ').replace(/ {2,}/g, ' ').trim();
  if (collapsed.length === 0) {
    return null;
  }
  return collapsed.length > MAX_API_ERROR_MESSAGE_LENGTH
    ? `${collapsed.slice(0, MAX_API_ERROR_MESSAGE_LENGTH)}…`
    : collapsed;
}

/** Construye el mensaje de error final para un `Response` no-OK: usa `detail`, luego
 * `title`, luego un genérico con el status HTTP — mismo orden de prioridad que antes de
 * T08, pero sanitizado (ver `sanitizeApiErrorText`). Siempre loguea el `problem+json`
 * original completo a consola para no perder detalle de debug al sanitizar. */
function buildApiErrorMessage(error: Record<string, unknown>, status: number): string {
  console.error('[api] error response', { status, error });
  return (
    sanitizeApiErrorText(error.detail) ??
    sanitizeApiErrorText(error.title) ??
    `Error ${status}`
  );
}

async function request<T>(path: string, options: RequestInit = {}): Promise<T> {
  const token = getToken();
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...(options.headers as Record<string, string> | undefined),
  };

  if (token) {
    headers['Authorization'] = `Bearer ${token}`;
  }

  const response = await fetch(`/api${path}`, {
    ...options,
    headers,
  });

  if (response.status === 401) {
    clearToken();
    window.location.href = '/login';
    throw new Error('Unauthorized');
  }

  if (!response.ok) {
    const error = await response.json().catch(() => ({ detail: response.statusText }));
    throw new Error(buildApiErrorMessage(error, response.status));
  }

  // 204 No Content
  if (response.status === 204) {
    return undefined as T;
  }

  return response.json();
}

async function requestBinary(path: string): Promise<Blob> {
  const token = getToken();
  const headers: Record<string, string> = {};
  if (token) {
    headers['Authorization'] = `Bearer ${token}`;
  }

  const response = await fetch(`/api${path}`, { headers });

  if (response.status === 401) {
    clearToken();
    window.location.href = '/login';
    throw new Error('Unauthorized');
  }

  if (!response.ok) {
    const error = await response.json().catch(() => ({ detail: response.statusText }));
    throw new Error(buildApiErrorMessage(error, response.status));
  }

  return response.blob();
}

// Auth
export const auth = {
  login: (data: LoginRequest) => request<LoginResponse>('/auth/login', { method: 'POST', body: JSON.stringify(data) }),
  me: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<CurrentUserResponse>(instanceId, 'GET', '/api/auth/me')
      : request<CurrentUserResponse>('/auth/me');
  },
};

// Auth remoto (specs/017-remote-local-agent) — login vía un agente identificado por InstanceId,
// a través del canal cifrado de extremo a extremo (FR-021/FR-021a). Deliberadamente separado de
// `auth` de arriba: ese sigue siendo el cliente contra el despliegue self-hosted actual
// (specs/001-016, en producción), este es el nuevo modo de acceso remoto — ambos coexisten en
// este fichero hasta que specs/017 FR-022 (sustitución) tenga más capacidades portadas que solo
// el login (ver tasks.md T044, "Nota de alcance").
export const remoteAuth = {
  login: async (instanceId: string, data: LoginRequest): Promise<LoginResponse> => {
    // Usa el mismo canal cacheado que el resto de operaciones remotas (ver más abajo) — el login
    // es la primera operación de la sesión, no una excepción que merezca su propio canal efímero.
    const channel = await getRemoteChannel(instanceId);
    return channel.request<LoginResponse>('POST', '/api/auth/login', data);
  },
  // specs/037-agent-mcp-server (T016/T017): mismo motivo que `login` de arriba — no exige sesión
  // remota previa (`remoteRequest` sí la exige, por eso no se usa aquí), las credenciales locales
  // del propio cuerpo son la prueba de identidad.
  linkKeycloak: async (instanceId: string, data: LinkKeycloakRequest): Promise<MemberResponse> => {
    const channel = await getRemoteChannel(instanceId);
    return channel.request<MemberResponse>('POST', '/api/members/link-keycloak', data);
  },
};

// Categories
export const categories = {
  getAll: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<CategoryResponse[]>(instanceId, 'GET', '/api/categories')
      : request<CategoryResponse[]>('/categories');
  },
  getById: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<CategoryResponse>(instanceId, 'GET', `/api/categories/${id}`)
      : request<CategoryResponse>(`/categories/${id}`);
  },
  create: (data: CreateCategoryRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<CategoryResponse>(instanceId, 'POST', '/api/categories', data as unknown as Record<string, unknown>)
      : request<CategoryResponse>('/categories', { method: 'POST', body: JSON.stringify(data) });
  },
  update: (id: number, data: UpdateCategoryRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<CategoryResponse>(instanceId, 'PUT', `/api/categories/${id}`, data as unknown as Record<string, unknown>)
      : request<CategoryResponse>(`/categories/${id}`, { method: 'PUT', body: JSON.stringify(data) });
  },
  delete: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'DELETE', `/api/categories/${id}`)
      : request<void>(`/categories/${id}`, { method: 'DELETE' });
  },
};

// Providers
export const providers = {
  getAll: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<ProviderResponse[]>(instanceId, 'GET', '/api/providers')
      : request<ProviderResponse[]>('/providers');
  },
  getById: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<ProviderResponse>(instanceId, 'GET', `/api/providers/${id}`)
      : request<ProviderResponse>(`/providers/${id}`);
  },
  create: (data: CreateProviderRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<ProviderResponse>(instanceId, 'POST', '/api/providers', data as unknown as Record<string, unknown>)
      : request<ProviderResponse>('/providers', { method: 'POST', body: JSON.stringify(data) });
  },
  update: (id: number, data: UpdateProviderRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<ProviderResponse>(instanceId, 'PUT', `/api/providers/${id}`, data as unknown as Record<string, unknown>)
      : request<ProviderResponse>(`/providers/${id}`, { method: 'PUT', body: JSON.stringify(data) });
  },
  delete: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'DELETE', `/api/providers/${id}`)
      : request<void>(`/providers/${id}`, { method: 'DELETE' });
  },
};

// Locations
export const locations = {
  getAll: (providerId?: number) => {
    const instanceId = getInstanceId();
    if (instanceId) {
      return remoteRequest<LocationResponse[]>(instanceId, 'GET', '/api/locations', { providerId });
    }
    return request<LocationResponse[]>(`/locations${providerId ? `?providerId=${providerId}` : ''}`);
  },
  getById: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<LocationResponse>(instanceId, 'GET', `/api/locations/${id}`)
      : request<LocationResponse>(`/locations/${id}`);
  },
  create: (data: CreateLocationRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<LocationResponse>(instanceId, 'POST', '/api/locations', data as unknown as Record<string, unknown>)
      : request<LocationResponse>('/locations', { method: 'POST', body: JSON.stringify(data) });
  },
  update: (id: number, data: UpdateLocationRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<LocationResponse>(instanceId, 'PUT', `/api/locations/${id}`, data as unknown as Record<string, unknown>)
      : request<LocationResponse>(`/locations/${id}`, { method: 'PUT', body: JSON.stringify(data) });
  },
  delete: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'DELETE', `/api/locations/${id}`)
      : request<void>(`/locations/${id}`, { method: 'DELETE' });
  },
};

// Generic Articles
export const genericArticles = {
  getAll: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<GenericArticleResponse[]>(instanceId, 'GET', '/api/genericarticles')
      : request<GenericArticleResponse[]>('/genericarticles');
  },
  getById: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<GenericArticleResponse>(instanceId, 'GET', `/api/genericarticles/${id}`)
      : request<GenericArticleResponse>(`/genericarticles/${id}`);
  },
  create: (data: CreateGenericArticleRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<GenericArticleResponse>(instanceId, 'POST', '/api/genericarticles', data as unknown as Record<string, unknown>)
      : request<GenericArticleResponse>('/genericarticles', { method: 'POST', body: JSON.stringify(data) });
  },
  update: (id: number, data: UpdateGenericArticleRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<GenericArticleResponse>(instanceId, 'PUT', `/api/genericarticles/${id}`, data as unknown as Record<string, unknown>)
      : request<GenericArticleResponse>(`/genericarticles/${id}`, { method: 'PUT', body: JSON.stringify(data) });
  },
  delete: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'DELETE', `/api/genericarticles/${id}`)
      : request<void>(`/genericarticles/${id}`, { method: 'DELETE' });
  },
};

// Article Equivalences
export const equivalences = {
  getAll: (genericArticleId?: number) => {
    const instanceId = getInstanceId();
    if (instanceId) {
      return remoteRequest<EquivalenceResponse[]>(instanceId, 'GET', '/api/articleequivalences', { genericArticleId });
    }
    return request<EquivalenceResponse[]>(`/articleequivalences${genericArticleId ? `?genericArticleId=${genericArticleId}` : ''}`);
  },
  create: (data: CreateEquivalenceRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<EquivalenceResponse>(instanceId, 'POST', '/api/articleequivalences', data as unknown as Record<string, unknown>)
      : request<EquivalenceResponse>('/articleequivalences', { method: 'POST', body: JSON.stringify(data) });
  },
  delete: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'DELETE', `/api/articleequivalences/${id}`)
      : request<void>(`/articleequivalences/${id}`, { method: 'DELETE' });
  },
};

// Members
export const members = {
  getAll: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<MemberResponse[]>(instanceId, 'GET', '/api/members')
      : request<MemberResponse[]>('/members');
  },
  getById: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<MemberResponse>(instanceId, 'GET', `/api/members/${id}`)
      : request<MemberResponse>(`/members/${id}`);
  },
  create: (data: CreateMemberRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<MemberResponse>(instanceId, 'POST', '/api/members', data as unknown as Record<string, unknown>)
      : request<MemberResponse>('/members', { method: 'POST', body: JSON.stringify(data) });
  },
  update: (id: number, data: UpdateMemberRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<MemberResponse>(instanceId, 'PUT', `/api/members/${id}`, data as unknown as Record<string, unknown>)
      : request<MemberResponse>(`/members/${id}`, { method: 'PUT', body: JSON.stringify(data) });
  },
  setPassword: (id: number, data: SetPasswordRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'PUT', `/api/members/${id}/password`, data as unknown as Record<string, unknown>)
      : request<void>(`/members/${id}/password`, { method: 'PUT', body: JSON.stringify(data) });
  },
  delete: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'DELETE', `/api/members/${id}`)
      : request<void>(`/members/${id}`, { method: 'DELETE' });
  },
};

// Tickets
// specs/018-agent-ticket-lifecycle (FR-011) fue el primero en cablearse contra el canal remoto —
// cada función comprueba `getInstanceId()` y elige el canal cifrado del agente o el `request()`
// self-hosted de siempre. El resto de dominios de este fichero siguen el mismo patrón desde una
// pasada posterior (UAT combinada de specs/029-032) — la única excepción documentada es
// `banks.learnFormat` (sin equivalente en el agente, ver su comentario).
export const tickets = {
  getAll: (params?: TicketFilterParams) => {
    const instanceId = getInstanceId();
    if (instanceId) {
      return remoteRequest<TicketResponse[]>(instanceId, 'GET', '/api/tickets', {
        fromDate: params?.fromDate,
        toDate: params?.toDate,
        memberId: params?.memberId,
      });
    }
    const query = new URLSearchParams();
    if (params?.fromDate) query.set('fromDate', params.fromDate);
    if (params?.toDate) query.set('toDate', params.toDate);
    if (params?.memberId !== undefined) query.set('memberId', String(params.memberId));
    const qs = query.toString();
    return request<TicketResponse[]>(`/tickets${qs ? `?${qs}` : ''}`);
  },
  getById: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<TicketResponse>(instanceId, 'GET', `/api/tickets/${id}`)
      : request<TicketResponse>(`/tickets/${id}`);
  },
  getDetail: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<TicketDetailResponse>(instanceId, 'GET', `/api/tickets/${id}`)
      : request<TicketDetailResponse>(`/tickets/${id}`);
  },
  getIds: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<number[]>(instanceId, 'GET', '/api/tickets/ids')
      : request<number[]>('/tickets/ids');
  },
  createManualExpense: (data: CreateManualExpenseRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<TicketResponse>(instanceId, 'POST', '/api/tickets', data as unknown as Record<string, unknown>)
      : request<TicketResponse>('/tickets', { method: 'POST', body: JSON.stringify(data) });
  },
  updateStatus: (id: number, data: StatusTransitionRequest) => {
    const instanceId = getInstanceId();
    type StatusResult = { id: number; validationStatus: string; processingStatus: string };
    return instanceId
      ? remoteRequest<StatusResult>(instanceId, 'PATCH', `/api/tickets/${id}/status`, data as unknown as Record<string, unknown>)
      : request<StatusResult>(`/tickets/${id}/status`, { method: 'PATCH', body: JSON.stringify(data) });
  },
  saveReview: (id: number, data: SaveTicketReviewRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<TicketDetailResponse>(instanceId, 'PUT', `/api/tickets/${id}/review`, data as unknown as Record<string, unknown>)
      : request<TicketDetailResponse>(`/tickets/${id}/review`, { method: 'PUT', body: JSON.stringify(data) });
  },
  getImage: async (id: number): Promise<Blob> => {
    const instanceId = getInstanceId();
    if (!instanceId) {
      return requestBinary(`/tickets/${id}/image`);
    }
    // El agente sirve la imagen dentro del propio canal cifrado, en Base64 (research.md R3 de
    // specs/018-agent-ticket-lifecycle) — no hay una ruta binaria aparte que violaría FR-021.
    const result = await remoteRequest<{ contentType: string; dataBase64: string }>(
      instanceId,
      'GET',
      `/api/tickets/${id}/image`,
    );
    const bytes = Uint8Array.from(atob(result.dataBase64), (c) => c.charCodeAt(0));
    return new Blob([bytes], { type: result.contentType });
  },
  normalize: (data: NormalizeRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<NormalizeResponse>(instanceId, 'POST', '/api/tickets/normalize', data as unknown as Record<string, unknown>)
      : request<NormalizeResponse>('/tickets/normalize', { method: 'POST', body: JSON.stringify(data) });
  },
  delete: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'DELETE', `/api/tickets/${id}`)
      : request<void>(`/tickets/${id}`, { method: 'DELETE' });
  },
};

// Periodic Expenses
export const periodicExpenses = {
  getAll: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<PeriodicExpenseResponse[]>(instanceId, 'GET', '/api/periodicexpenses')
      : request<PeriodicExpenseResponse[]>('/periodicexpenses');
  },
  getById: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<PeriodicExpenseResponse>(instanceId, 'GET', `/api/periodicexpenses/${id}`)
      : request<PeriodicExpenseResponse>(`/periodicexpenses/${id}`);
  },
  create: (data: CreatePeriodicExpenseRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<PeriodicExpenseResponse>(instanceId, 'POST', '/api/periodicexpenses', data as unknown as Record<string, unknown>)
      : request<PeriodicExpenseResponse>('/periodicexpenses', { method: 'POST', body: JSON.stringify(data) });
  },
  update: (id: number, data: UpdatePeriodicExpenseRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<PeriodicExpenseResponse>(instanceId, 'PUT', `/api/periodicexpenses/${id}`, data as unknown as Record<string, unknown>)
      : request<PeriodicExpenseResponse>(`/periodicexpenses/${id}`, { method: 'PUT', body: JSON.stringify(data) });
  },
  delete: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'DELETE', `/api/periodicexpenses/${id}`)
      : request<void>(`/periodicexpenses/${id}`, { method: 'DELETE' });
  },
};

// Dashboard
export const dashboard = {
  getSummary: (fromDate?: string, toDate?: string) => {
    const instanceId = getInstanceId();
    if (instanceId) {
      // Requeridos por domain::dashboard::DashboardQuery (agent/src/domain/dashboard.rs) — a
      // diferencia del self-hosted, no son opcionales del lado del agente.
      return remoteRequest<DashboardSummaryResponse>(instanceId, 'GET', '/api/dashboard/summary', {
        fromDate,
        toDate,
      });
    }
    const query = new URLSearchParams();
    if (fromDate) query.set('fromDate', fromDate);
    if (toDate) query.set('toDate', toDate);
    const qs = query.toString();
    return request<DashboardSummaryResponse>(`/dashboard/summary${qs ? `?${qs}` : ''}`);
  },
};

// specs/041-common-report-filters (US1): un único punto que conoce las 15 claves del filtro
// común — añadir un campo nuevo a `ReportFilterParams` solo exige tocar aquí, no en cada llamador.
function reportFilterEntries(filters?: ReportFilterParams): [string, string][] {
  if (!filters) return [];
  return Object.entries(filters)
    .filter(([, v]) => v !== undefined && v !== null && v !== '')
    .map(([k, v]) => [k, String(v)]);
}

// Bug real (specs/041, encontrado en verificación en vivo T023): un cuerpo JSON no es una query
// string — los campos numéricos (genericArticleId, categoryId, providerId...) deben viajar como
// number, no como string, o el agente (`ReportFilter`, campos `Option<i64>`) falla al deserializar
// y `parse_body_or_default` lo silencia devolviendo el filtro entero vacío (mensaje de error
// engañoso: "falta categoryId" en vez de reflejar el fallo real de tipos). `reportFilterEntries`
// sigue sirviendo solo para construir `URLSearchParams` (modo self-hosted / export CSV), donde
// todo tiene que ser string por definición.
function reportFilterBody(filters?: ReportFilterParams): Record<string, unknown> {
  if (!filters) return {};
  return Object.fromEntries(
    Object.entries(filters).filter(([, v]) => v !== undefined && v !== null && v !== '')
  );
}

// Reports
export const reports = {
  getReport: (type: ReportType, filters?: ReportFilterParams) => {
    const instanceId = getInstanceId();
    if (instanceId) {
      return remoteRequest<ReportResponse>(instanceId, 'GET', `/api/reports/${type}`, reportFilterBody(filters));
    }
    const query = new URLSearchParams(reportFilterEntries(filters));
    const qs = query.toString();
    return request<ReportResponse>(`/reports/${type}${qs ? `?${qs}` : ''}`);
  },
  exportCsv: async (type: ReportType, filters?: ReportFilterParams): Promise<Blob> => {
    const instanceId = getInstanceId();
    if (instanceId) {
      // El agente devuelve el CSV como string dentro del JSON cifrado (research.md R2 de
      // specs/026-agent-reports), no como un cuerpo binario aparte — se envuelve en un Blob aquí
      // para que el resto del código (descarga de fichero) no distinga los dos modos.
      const result = await remoteRequest<{ csv: string }>(
        instanceId,
        'GET',
        `/api/reports/${type}/export`,
        reportFilterBody(filters),
      );
      return new Blob([result.csv], { type: 'text/csv' });
    }
    const query = new URLSearchParams(reportFilterEntries(filters));
    const qs = query.toString();
    return requestBinary(`/reports/${type}/export${qs ? `?${qs}` : ''}`);
  },
};

// specs/041-common-report-filters (US4): sin filtro de periodo — analiza todo el histórico.
export const recurringExpenses = {
  list: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<RecurringExpenseProposal[]>(instanceId, 'GET', '/api/recurring-expenses')
      : request<RecurringExpenseProposal[]>('/recurring-expenses');
  },
};

// specs/042-personal-price-index: evolución de precios e IPC personal.
export interface PriceIndexEvolutionParams {
  fromDate?: string;
  toDate?: string;
}

export const priceIndex = {
  // T006 (US1): evolución del precio unitario normalizado de un artículo genérico.
  getEvolution: (genericArticleId: number, filters?: PriceIndexEvolutionParams) => {
    const instanceId = getInstanceId();
    const body = { genericArticleId, ...filters };
    if (instanceId) {
      return remoteRequest<ArticlePriceEvolution>(
        instanceId,
        'GET',
        '/api/price-index/evolution',
        body,
      );
    }
    const query = new URLSearchParams(
      Object.entries(body)
        .filter(([, v]) => v !== undefined && v !== null && v !== '')
        .map(([k, v]) => [k, String(v)]),
    );
    return request<ArticlePriceEvolution>(`/price-index/evolution?${query.toString()}`);
  },
  // T011 (US2): descomposición de gasto en efecto-precio/efecto-cantidad — exactamente uno de
  // genericArticleId/categoryId (FR-005).
  getSpendDecomposition: (params: {
    genericArticleId?: number;
    categoryId?: number;
    period1From: string;
    period1To: string;
    period2From: string;
    period2To: string;
  }) => {
    const instanceId = getInstanceId();
    if (instanceId) {
      return remoteRequest<ArticleSpendDecomposition | CategorySpendDecomposition>(
        instanceId,
        'GET',
        '/api/price-index/spend-decomposition',
        params,
      );
    }
    const query = new URLSearchParams(
      Object.entries(params)
        .filter(([, v]) => v !== undefined && v !== null && v !== '')
        .map(([k, v]) => [k, String(v)]),
    );
    return request<ArticleSpendDecomposition | CategorySpendDecomposition>(
      `/price-index/spend-decomposition?${query.toString()}`,
    );
  },
  // T016 (US3): periodo base fijo del IPC personal.
  getSettings: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<PriceIndexSettings>(instanceId, 'GET', '/api/price-index/settings')
      : request<PriceIndexSettings>('/price-index/settings');
  },
  setSettings: (s: { baseFromDate: string; baseToDate: string }) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<PriceIndexSettings>(instanceId, 'PUT', '/api/price-index/settings', s)
      : request<PriceIndexSettings>('/price-index/settings', { method: 'PUT', body: JSON.stringify(s) });
  },
  getIpc: (toDate: string) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<PersonalPriceIndex>(instanceId, 'GET', '/api/price-index/ipc', { toDate })
      : request<PersonalPriceIndex>(`/price-index/ipc?toDate=${encodeURIComponent(toDate)}`);
  },
  // T020 (US4): comparación de precio normalizado entre establecimientos.
  compareEstablishments: (genericArticleId: number, filters?: PriceIndexEvolutionParams) => {
    const instanceId = getInstanceId();
    const body = { genericArticleId, ...filters };
    if (instanceId) {
      return remoteRequest<EstablishmentPriceComparison>(
        instanceId,
        'GET',
        '/api/price-index/establishment-comparison',
        body,
      );
    }
    const query = new URLSearchParams(
      Object.entries(body)
        .filter(([, v]) => v !== undefined && v !== null && v !== '')
        .map(([k, v]) => [k, String(v)]),
    );
    return request<EstablishmentPriceComparison>(
      `/price-index/establishment-comparison?${query.toString()}`,
    );
  },
};

// Distingue las dos formas de respuesta de getSpendDecomposition sin depender de qué parámetro
// se envió (más robusto ante refactors del llamador).
export function isCategorySpendDecomposition(
  d: ArticleSpendDecomposition | CategorySpendDecomposition,
): d is CategorySpendDecomposition {
  return 'articles' in d;
}

// Settings
export const settings = {
  getAll: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<SettingsResponse>(instanceId, 'GET', '/api/settings')
      : request<SettingsResponse>('/settings');
  },
  update: (data: UpdateSettingsRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<SettingsResponse>(instanceId, 'PUT', '/api/settings', data as unknown as Record<string, unknown>)
      : request<SettingsResponse>('/settings', { method: 'PUT', body: JSON.stringify(data) });
  },
};

// Backups
export const backups = {
  list: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BackupListResponse>(instanceId, 'GET', '/api/backups')
      : request<BackupListResponse>('/backups');
  },
  trigger: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<TriggerBackupResponse>(instanceId, 'POST', '/api/backups/trigger')
      : request<TriggerBackupResponse>('/backups/trigger', { method: 'POST' });
  },
  restore: (filename: string) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'POST', `/api/backups/${encodeURIComponent(filename)}/restore`)
      : request<void>(`/backups/${encodeURIComponent(filename)}/restore`, { method: 'POST' });
  },
  getSettings: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BackupSettingsDto>(instanceId, 'GET', '/api/backups/settings')
      : request<BackupSettingsDto>('/backups/settings');
  },
  updateSettings: (data: UpdateBackupSettingsRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BackupSettingsDto>(instanceId, 'PUT', '/api/backups/settings', data as unknown as Record<string, unknown>)
      : request<BackupSettingsDto>('/backups/settings', { method: 'PUT', body: JSON.stringify(data) });
  },
  getStatus: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BackupStatusResponse>(instanceId, 'GET', '/api/backups/status')
      : request<BackupStatusResponse>('/backups/status');
  },
};

// Seed (base / demo data and reset)
export const seed = {
  status: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<SeedStatusResponse>(instanceId, 'GET', '/api/seed/status')
      : request<SeedStatusResponse>('/seed/status');
  },
  loadBase: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<SeedLoadResponse>(instanceId, 'POST', '/api/seed/base')
      : request<SeedLoadResponse>('/seed/base', { method: 'POST' });
  },
  loadDemo: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<SeedLoadResponse>(instanceId, 'POST', '/api/seed/demo')
      : request<SeedLoadResponse>('/seed/demo', { method: 'POST' });
  },
  reset: (confirm: string) => {
    const instanceId = getInstanceId();
    const body = { confirm };
    return instanceId
      ? remoteRequest<SeedResetResponse>(instanceId, 'POST', '/api/seed/reset', body)
      : request<SeedResetResponse>('/seed/reset', { method: 'POST', body: JSON.stringify(body) });
  },
};

// Banks
export const banks = {
  getAll: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BankResponse[]>(instanceId, 'GET', '/api/banks')
      : request<BankResponse[]>('/banks');
  },
  getById: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BankResponse>(instanceId, 'GET', `/api/banks/${id}`)
      : request<BankResponse>(`/banks/${id}`);
  },
  create: (data: CreateBankRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BankResponse>(instanceId, 'POST', '/api/banks', data as unknown as Record<string, unknown>)
      : request<BankResponse>('/banks', { method: 'POST', body: JSON.stringify(data) });
  },
  update: (id: number, data: UpdateBankRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BankResponse>(instanceId, 'PUT', `/api/banks/${id}`, data as unknown as Record<string, unknown>)
      : request<BankResponse>(`/banks/${id}`, { method: 'PUT', body: JSON.stringify(data) });
  },
  delete: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'DELETE', `/api/banks/${id}`)
      : request<void>(`/banks/${id}`, { method: 'DELETE' });
  },
  // Sin equivalente en el agente (specs/024-agent-bank-import dejó fuera de alcance el formato de
  // CSV aprendido por IA, specs/007 FR-001 — usa un formato fijo simplificado en su lugar,
  // research.md R1 de esa spec) — solo funciona en modo self-hosted.
  learnFormat: (id: number, file: File) => {
    const formData = new FormData();
    formData.append('file', file);
    return fetch(`/api/banks/${id}/learn-format`, {
      method: 'POST',
      headers: { Authorization: `Bearer ${getToken()}` },
      body: formData,
    }).then(async (res) => {
      if (!res.ok) {
        const err = await res.json().catch(() => ({ detail: res.statusText }));
        throw new Error(err.detail || err.title || `Error ${res.status}`);
      }
      return res.json() as Promise<BankResponse>;
    });
  },
};

// Bank Accounts
export const bankAccounts = {
  getAll: (bankId?: number) => {
    const instanceId = getInstanceId();
    if (instanceId) {
      return remoteRequest<BankAccountResponse[]>(instanceId, 'GET', '/api/bankaccounts', { bankId });
    }
    return request<BankAccountResponse[]>(`/bankaccounts${bankId ? `?bankId=${bankId}` : ''}`);
  },
  getById: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BankAccountResponse>(instanceId, 'GET', `/api/bankaccounts/${id}`)
      : request<BankAccountResponse>(`/bankaccounts/${id}`);
  },
  create: (data: CreateBankAccountRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BankAccountResponse>(instanceId, 'POST', '/api/bankaccounts', data as unknown as Record<string, unknown>)
      : request<BankAccountResponse>('/bankaccounts', { method: 'POST', body: JSON.stringify(data) });
  },
  update: (id: number, data: UpdateBankAccountRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BankAccountResponse>(instanceId, 'PUT', `/api/bankaccounts/${id}`, data as unknown as Record<string, unknown>)
      : request<BankAccountResponse>(`/bankaccounts/${id}`, { method: 'PUT', body: JSON.stringify(data) });
  },
  delete: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'DELETE', `/api/bankaccounts/${id}`)
      : request<void>(`/bankaccounts/${id}`, { method: 'DELETE' });
  },
  updateMembers: (id: number, data: UpdateBankAccountMembersRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BankAccountResponse>(instanceId, 'PUT', `/api/bankaccounts/${id}/members`, data as unknown as Record<string, unknown>)
      : request<BankAccountResponse>(`/bankaccounts/${id}/members`, { method: 'PUT', body: JSON.stringify(data) });
  },
  getBalance: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BankAccountBalanceResponse>(instanceId, 'GET', `/api/bankaccounts/${id}/balance`)
      : request<BankAccountBalanceResponse>(`/bankaccounts/${id}/balance`);
  },
};

/** Convierte un `File` a base64 puro (sin el prefijo `data:...;base64,`) — el agente espera
 * `contentBase64` en el JSON del canal cifrado (contracts/rpc-operations.md de
 * specs/024-agent-bank-import), no un `multipart/form-data` como el backend self-hosted. */
function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const result = reader.result as string;
      resolve(result.slice(result.indexOf(',') + 1));
    };
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}

// Bank Statement Imports
export const bankStatementImports = {
  list: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BankStatementImportResponse[]>(instanceId, 'GET', '/api/bank-imports')
      : request<BankStatementImportResponse[]>('/bank-imports');
  },
  getById: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BankStatementImportResponse>(instanceId, 'GET', `/api/bank-imports/${id}`)
      : request<BankStatementImportResponse>(`/bank-imports/${id}`);
  },
  uploadAndParse: async (bankId: number, bankAccountId: number, file: File) => {
    const instanceId = getInstanceId();
    if (instanceId) {
      const contentBase64 = await fileToBase64(file);
      return remoteRequest<BankStatementImportResponse>(instanceId, 'POST', '/api/bank-imports/upload', {
        bankId,
        bankAccountId,
        fileName: file.name,
        contentBase64,
      });
    }
    const formData = new FormData();
    formData.append('bankId', String(bankId));
    formData.append('bankAccountId', String(bankAccountId));
    formData.append('file', file);
    return fetch('/api/bank-imports/upload', {
      method: 'POST',
      headers: { Authorization: `Bearer ${getToken()}` },
      body: formData,
    }).then(async (res) => {
      if (!res.ok) {
        const err = await res.json().catch(() => ({ detail: res.statusText }));
        throw new Error(err.detail || err.title || `Error ${res.status}`);
      }
      return res.json() as Promise<BankStatementImportResponse>;
    });
  },
  getRecords: (importId: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<BankStatementRecordResponse[]>(instanceId, 'GET', `/api/bank-imports/${importId}/records`)
      : request<BankStatementRecordResponse[]>(`/bank-imports/${importId}/records`);
  },
  getReview: (importId: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<ImportReviewResponse>(instanceId, 'GET', `/api/bank-imports/${importId}/review`)
      : request<ImportReviewResponse>(`/bank-imports/${importId}/review`);
  },
  confirm: (importId: number, data: ConfirmImportRequest) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<ConfirmImportResponse>(instanceId, 'POST', `/api/bank-imports/${importId}/confirm`, data as unknown as Record<string, unknown>)
      : request<ConfirmImportResponse>(`/bank-imports/${importId}/confirm`, { method: 'POST', body: JSON.stringify(data) });
  },
  deleteImport: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<void>(instanceId, 'DELETE', `/api/bank-imports/${id}`)
      : request<void>(`/bank-imports/${id}`, { method: 'DELETE' });
  },
};

// Service Catalog (AI providers)
export const serviceCatalog = {
  getVisionProviders: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<ServiceCatalogEntry[]>(instanceId, 'GET', '/api/providers/vision')
      : request<ServiceCatalogEntry[]>('/providers/vision');
  },
  getTextProviders: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<ServiceCatalogEntry[]>(instanceId, 'GET', '/api/providers/text')
      : request<ServiceCatalogEntry[]>('/providers/text');
  },
  testConnection: (params: { service: string; provider: string; apiKey?: string; model?: string; baseUrl?: string }) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<{ success: boolean; error?: string; latencyMs: number }>(
          instanceId,
          'POST',
          '/api/providers/test-connection',
          params,
        )
      : request<{ success: boolean; error?: string; latencyMs: number }>('/providers/test-connection', {
          method: 'POST',
          body: JSON.stringify(params),
        });
  },
};

// specs/043-mcp-standard-prompts: catálogo de prompts MCP gestionado desde Configuración.
export const mcpPrompts = {
  list: () => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<McpPrompt[]>(instanceId, 'GET', '/api/mcp-prompts')
      : request<McpPrompt[]>('/mcp-prompts');
  },
  create: (data: PromptInput) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<McpPrompt>(instanceId, 'POST', '/api/mcp-prompts', data as unknown as Record<string, unknown>)
      : request<McpPrompt>('/mcp-prompts', { method: 'POST', body: JSON.stringify(data) });
  },
  update: (id: number, data: PromptInput) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<McpPrompt>(instanceId, 'PUT', `/api/mcp-prompts/${id}`, data as unknown as Record<string, unknown>)
      : request<McpPrompt>(`/mcp-prompts/${id}`, { method: 'PUT', body: JSON.stringify(data) });
  },
  setVisibility: (id: number, isPublic: boolean) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<McpPrompt>(instanceId, 'PUT', `/api/mcp-prompts/${id}/visibility`, { isPublic })
      : request<McpPrompt>(`/mcp-prompts/${id}/visibility`, { method: 'PUT', body: JSON.stringify({ isPublic }) });
  },
  restore: (id: number) => {
    const instanceId = getInstanceId();
    return instanceId
      ? remoteRequest<McpPrompt>(instanceId, 'POST', `/api/mcp-prompts/${id}/restore`)
      : request<McpPrompt>(`/mcp-prompts/${id}/restore`, { method: 'POST' });
  },
};
