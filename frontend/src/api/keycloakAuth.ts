// specs/037-agent-mcp-server (T017, research.md Decisión 3, `contracts/account-linking-page.md`):
// sesión de Keycloak en el navegador para `/<InstanceId>/mcp/link` — Authorization Code + PKCE
// (RFC 7636), sin client secret (cliente público, no puede guardar uno en el bundle que se sirve
// a cualquiera). No existía ninguna integración de Keycloak en el frontend antes de esta tarea —
// `mcp-auth` (`mcp-gateway/crates/mcp-auth`) es una cosa completamente distinta: registra al
// propio `mcp-gateway` (o a un cliente MCP como Claude) como cliente OAuth vía DCR, servidor a
// servidor — nada que ver con que un humano tenga una sesión de navegador aquí.
//
// Requiere un cliente PÚBLICO ya registrado en el realm de Keycloak, con `redirect_uri` apuntando
// a esta misma página (`/<InstanceId>/mcp/link`) — configuración real de Keycloak que solo puede
// hacer quien administra el realm, ver `VITE_KEYCLOAK_*` en `.env.worker`.

const STORAGE_PREFIX = 'gf_mcp_link_kc_';

export interface KeycloakConfig {
  baseUrl: string;
  realm: string;
  clientId: string;
}

/** `null` si `VITE_KEYCLOAK_*` no está configurado — la página lo trata como "MCP no disponible
 * todavía en este despliegue" en vez de intentar un flujo OAuth roto. */
export function getKeycloakConfig(): KeycloakConfig | null {
  const baseUrl = import.meta.env.VITE_KEYCLOAK_BASE_URL as string | undefined;
  const realm = import.meta.env.VITE_KEYCLOAK_REALM as string | undefined;
  const clientId = import.meta.env.VITE_KEYCLOAK_CLIENT_ID as string | undefined;
  if (!baseUrl || !realm || !clientId) return null;
  return { baseUrl, realm, clientId };
}

export interface KeycloakIdentity {
  sub: string;
  email: string | null;
}

interface StoredSession extends KeycloakIdentity {
  expiresAt: number;
}

// ── PKCE (RFC 7636) ──────────────────────────────────────────────────────────

function base64UrlEncode(bytes: Uint8Array): string {
  let binary = '';
  for (const b of bytes) binary += String.fromCharCode(b);
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function base64UrlDecode(value: string): string {
  const normalized = value.replace(/-/g, '+').replace(/_/g, '/');
  const padded = normalized.padEnd(normalized.length + ((4 - (normalized.length % 4)) % 4), '=');
  const bytes = Uint8Array.from(atob(padded), (c) => c.charCodeAt(0));
  return new TextDecoder().decode(bytes);
}

function randomUrlSafeString(byteLength: number): string {
  const bytes = new Uint8Array(byteLength);
  crypto.getRandomValues(bytes);
  return base64UrlEncode(bytes);
}

async function codeChallengeFromVerifier(verifier: string): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(verifier));
  return base64UrlEncode(new Uint8Array(digest));
}

// ── Authorization Code flow ──────────────────────────────────────────────────

export function buildAuthorizeUrl(
  config: KeycloakConfig,
  redirectUri: string,
  state: string,
  codeChallenge: string,
): string {
  const url = new URL(
    `${config.baseUrl.replace(/\/$/, '')}/realms/${config.realm}/protocol/openid-connect/auth`,
  );
  url.searchParams.set('client_id', config.clientId);
  url.searchParams.set('redirect_uri', redirectUri);
  url.searchParams.set('response_type', 'code');
  url.searchParams.set('scope', 'openid email');
  url.searchParams.set('state', state);
  url.searchParams.set('code_challenge', codeChallenge);
  url.searchParams.set('code_challenge_method', 'S256');
  return url.toString();
}

/** Redirige de verdad (`window.location.href`) — nunca vuelve, salvo cuando Keycloak ya tiene una
 * sesión SSO activa en este navegador: entonces redirige de inmediato de vuelta con el código
 * (`redirectUri`), sin mostrar ningún formulario — es Keycloak, no esta página, quien decide eso. */
export async function startLogin(config: KeycloakConfig, redirectUri: string): Promise<void> {
  const state = randomUrlSafeString(24);
  const verifier = randomUrlSafeString(48);
  sessionStorage.setItem(verifierKey(state), verifier);
  const challenge = await codeChallengeFromVerifier(verifier);
  window.location.href = buildAuthorizeUrl(config, redirectUri, state, challenge);
}

export function parseCallbackParams(search: string): { code: string; state: string } | null {
  const params = new URLSearchParams(search);
  const code = params.get('code');
  const state = params.get('state');
  return code && state ? { code, state } : null;
}

function decodeIdTokenClaims(idToken: string): KeycloakIdentity {
  const payload = idToken.split('.')[1];
  if (!payload) throw new Error('id_token con formato inválido');
  const claims = JSON.parse(base64UrlDecode(payload)) as { sub: string; email?: string };
  return { sub: claims.sub, email: claims.email ?? null };
}

interface TokenExchangeResult extends KeycloakIdentity {
  accessToken: string;
  idToken: string;
  expiresAt: number;
}

export async function exchangeCodeForTokens(
  config: KeycloakConfig,
  code: string,
  redirectUri: string,
  codeVerifier: string,
): Promise<TokenExchangeResult> {
  const tokenUrl = `${config.baseUrl.replace(/\/$/, '')}/realms/${config.realm}/protocol/openid-connect/token`;
  const body = new URLSearchParams({
    grant_type: 'authorization_code',
    client_id: config.clientId,
    code,
    redirect_uri: redirectUri,
    code_verifier: codeVerifier,
  });
  const response = await fetch(tokenUrl, {
    method: 'POST',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
    body,
  });
  if (!response.ok) {
    throw new Error('No se pudo completar el inicio de sesión con Keycloak');
  }
  const tokens = (await response.json()) as {
    access_token: string;
    id_token: string;
    expires_in: number;
  };
  const identity = decodeIdTokenClaims(tokens.id_token);
  return {
    ...identity,
    accessToken: tokens.access_token,
    idToken: tokens.id_token,
    expiresAt: Date.now() + tokens.expires_in * 1000,
  };
}

// ── Sesión cacheada en esta pestaña (sessionStorage) ─────────────────────────

function sessionKey(): string {
  return `${STORAGE_PREFIX}session`;
}

function verifierKey(state: string): string {
  return `${STORAGE_PREFIX}verifier_${state}`;
}

export function loadCachedSession(): StoredSession | null {
  const raw = sessionStorage.getItem(sessionKey());
  if (!raw) return null;
  try {
    const stored = JSON.parse(raw) as StoredSession;
    return stored.expiresAt > Date.now() ? stored : null;
  } catch {
    return null;
  }
}

export function storeSession(result: TokenExchangeResult): void {
  const stored: StoredSession = { sub: result.sub, email: result.email, expiresAt: result.expiresAt };
  sessionStorage.setItem(sessionKey(), JSON.stringify(stored));
}

/** Se lee una única vez — el `code_verifier` de un `state` ya usado no debe reutilizarse
 * (protege contra reenviar el mismo código dos veces, p. ej. al refrescar la página). */
export function consumeVerifier(state: string): string | null {
  const key = verifierKey(state);
  const value = sessionStorage.getItem(key);
  if (value !== null) sessionStorage.removeItem(key);
  return value;
}
