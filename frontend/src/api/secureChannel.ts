/**
 * Canal cifrado de extremo a extremo por sesión de navegador (FR-021, FR-021a).
 *
 * Cloudflare (Worker + Durable Object) nunca ve el contenido en claro de una petición u
 * operación de negocio — solo retransmite bytes cifrados. Usa las mismas primitivas que el
 * agente Rust (`agent/src/crypto/`, research.md R5) para poder interoperar byte a byte:
 * X25519 (ECDH efímero) + HKDF-SHA256 (derivación de clave) + ChaCha20-Poly1305 (AEAD de payload).
 *
 * Se usan las implementaciones puramente JS de `@noble/*` (auditadas, sin dependencias) en vez
 * de `SubtleCrypto` porque el soporte nativo de X25519 en navegadores todavía no es universal —
 * a diferencia del Worker (runtime único y controlado, donde sí se usa WebCrypto nativo, ver
 * `worker/src/crypto.ts`).
 */

import { x25519 } from '@noble/curves/ed25519.js';
import { chacha20poly1305 } from '@noble/ciphers/chacha.js';
import { hkdf } from '@noble/hashes/hkdf.js';
import { sha256 } from '@noble/hashes/sha2.js';

const HKDF_INFO = new TextEncoder().encode('gastos-familiares/session-key/v1');
const NONCE_LEN = 12;

function bytesToHex(bytes: Uint8Array): string {
  return Array.from(bytes)
    .map((b) => b.toString(16).padStart(2, '0'))
    .join('');
}

function hexToBytes(hex: string): Uint8Array {
  const bytes = new Uint8Array(hex.length / 2);
  for (let i = 0; i < bytes.length; i++) {
    bytes[i] = parseInt(hex.substring(i * 2, i * 2 + 2), 16);
  }
  return bytes;
}

function bytesToBase64(bytes: Uint8Array): string {
  let binary = '';
  for (const b of bytes) binary += String.fromCharCode(b);
  return btoa(binary);
}

function base64ToBytes(b64: string): Uint8Array {
  const binary = atob(b64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

export class SecureChannelError extends Error {
  /** Código de estado HTTP de la operación, cuando se conoce (ver `request()`). */
  readonly status?: number;

  constructor(message: string, status?: number) {
    super(message);
    this.status = status;
  }
}

/**
 * Un `SecureChannel` representa el `EncryptionHandshake` de `data-model.md`: una clave de sesión
 * efímera, negociada una vez por sesión de navegador, nunca reutilizada entre sesiones.
 */
export class SecureChannel {
  readonly instanceId: string;
  readonly sessionId: string;
  private readonly sessionKey: Uint8Array;

  private constructor(instanceId: string, sessionId: string, sessionKey: Uint8Array) {
    this.instanceId = instanceId;
    this.sessionId = sessionId;
    this.sessionKey = sessionKey;
  }

  /**
   * Negocia una nueva sesión cifrada contra el agente de `instanceId` (FR-021a): genera un par
   * efímero X25519, lo envía vía el relay del Worker (`POST /<InstanceId>/session-init`), y
   * deriva la clave de sesión AEAD del secreto compartido — la clave nunca sale de esta función.
   */
  static async establish(instanceId: string): Promise<SecureChannel> {
    const sessionId = crypto.randomUUID();
    const browserPrivateKey = x25519.utils.randomSecretKey();
    const browserPublicKey = x25519.getPublicKey(browserPrivateKey);

    const response = await fetch(`/${instanceId}/session-init`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        session_id: sessionId,
        instance_id: instanceId,
        browser_ephemeral_pubkey: bytesToHex(browserPublicKey),
      }),
    });

    if (!response.ok) {
      throw new SecureChannelError(
        response.status === 503
          ? 'La instancia no está disponible.'
          : `No se pudo establecer el canal cifrado (HTTP ${response.status}).`,
      );
    }

    const { agent_ephemeral_pubkey: agentPublicKeyHex } = (await response.json()) as {
      agent_ephemeral_pubkey: string;
    };
    const agentPublicKey = hexToBytes(agentPublicKeyHex);

    const sharedSecret = x25519.getSharedSecret(browserPrivateKey, agentPublicKey);
    const sessionKey = hkdf(sha256, sharedSecret, undefined, HKDF_INFO, 32);

    return new SecureChannel(instanceId, sessionId, sessionKey);
  }

  private encrypt(plaintext: Uint8Array): Uint8Array {
    const nonce = crypto.getRandomValues(new Uint8Array(NONCE_LEN));
    const ciphertext = chacha20poly1305(this.sessionKey, nonce).encrypt(plaintext);
    const out = new Uint8Array(NONCE_LEN + ciphertext.length);
    out.set(nonce, 0);
    out.set(ciphertext, NONCE_LEN);
    return out;
  }

  private decrypt(data: Uint8Array): Uint8Array {
    if (data.length < NONCE_LEN) {
      throw new SecureChannelError('Respuesta cifrada con formato inválido.');
    }
    const nonce = data.subarray(0, NONCE_LEN);
    const ciphertext = data.subarray(NONCE_LEN);
    try {
      return chacha20poly1305(this.sessionKey, nonce).decrypt(ciphertext);
    } catch {
      throw new SecureChannelError('No se pudo descifrar la respuesta (clave incorrecta o datos manipulados).');
    }
  }

  /**
   * Ejecuta una operación de negocio a través del canal cifrado (`contracts/http-api-gateway.md`).
   * `method`/`path` identifican la operación tal cual el contrato REST ya existente de
   * `specs/006-rest-api-and-auth` (p. ej. `GET`, `/api/tickets`) — el agente despacha por ese
   * método "lógico". El transporte HTTP real siempre es POST: la Fetch API prohíbe enviar `body`
   * en peticiones GET, y el payload cifrado (que incluye el token de sesión, FR-024) siempre
   * viaja en el body — corrección descubierta al validar la Fase 6 (T043). El método lógico viaja
   * en `X-HTTP-Method-Override` para que el Worker construya la misma `operation` que antes.
   */
  async request<TResponse>(method: string, path: string, body?: unknown): Promise<TResponse> {
    const plaintext = new TextEncoder().encode(body !== undefined ? JSON.stringify(body) : '{}');
    const encrypted = this.encrypt(plaintext);

    const response = await fetch(`/${this.instanceId}${path}`, {
      method: 'POST',
      headers: {
        'Content-Type': 'text/plain',
        'X-Session-Id': this.sessionId,
        'X-HTTP-Method-Override': method,
      },
      body: bytesToBase64(encrypted),
    });

    if (response.status === 503) {
      throw new SecureChannelError('La instancia no está disponible.', 503);
    }
    if (response.status === 504) {
      throw new SecureChannelError('Tiempo de espera agotado.', 504);
    }

    const responseBodyB64 = await response.text();

    // Corrección descubierta al cablear specs/018-agent-ticket-lifecycle (primer consumidor real
    // de operaciones de negocio distintas del login): los errores de negocio del agente
    // (`contracts/rpc-operations.md`, mapeo de errores) viajan con cuerpo VACÍO y sin cifrar — no
    // hay datos que descifrar (ver el comentario de `dispatch()` en `agent/src/rpc/dispatch.rs`).
    // Antes de esta corrección, `request()` intentaba descifrar incondicionalmente y CUALQUIER
    // error de negocio (404/400/401/500) llegaba al frontend como un `SecureChannelError`
    // genérico de "formato inválido" en vez de reflejar el código de estado real.
    if (!response.ok) {
      throw new SecureChannelError(`Error ${response.status}`, response.status);
    }

    // Una respuesta de éxito sin cuerpo (p. ej. un borrado) tampoco lleva nada que descifrar.
    if (responseBodyB64.length === 0) {
      return undefined as TResponse;
    }

    const decrypted = this.decrypt(base64ToBytes(responseBodyB64));
    const decoded = new TextDecoder().decode(decrypted);
    return (decoded.length > 0 ? JSON.parse(decoded) : undefined) as TResponse;
  }
}
