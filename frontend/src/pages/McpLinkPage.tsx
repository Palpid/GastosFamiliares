import { useEffect, useState } from 'react';
import toast from 'react-hot-toast';
import { getInstanceId, remoteAuth } from '../api/client';
import {
  getKeycloakConfig,
  startLogin,
  parseCallbackParams,
  exchangeCodeForTokens,
  consumeVerifier,
  loadCachedSession,
  storeSession,
  type KeycloakIdentity,
} from '../api/keycloakAuth';

// specs/037-agent-mcp-server (T017, `contracts/account-linking-page.md`): vincula la cuenta de
// Keycloak de la sesión de navegador actual con un Member local, vía sus credenciales locales
// (mismo formulario que `LoginPage.tsx`) — nunca vuelve a pedir la contraseña de Keycloak.
type Phase = 'checking' | 'redirecting' | 'ready' | 'linked' | 'config-missing' | 'error';

export function McpLinkPage() {
  const [phase, setPhase] = useState<Phase>('checking');
  const [identity, setIdentity] = useState<KeycloakIdentity | null>(null);
  const [errorMessage, setErrorMessage] = useState('');
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [submitting, setSubmitting] = useState(false);

  const instanceId = getInstanceId();

  useEffect(() => {
    const config = getKeycloakConfig();
    if (!config) {
      setPhase('config-missing');
      return;
    }

    const cached = loadCachedSession();
    if (cached) {
      setIdentity(cached);
      setPhase('ready');
      return;
    }

    const redirectUri = `${window.location.origin}${window.location.pathname}`;
    const callback = parseCallbackParams(window.location.search);
    if (callback) {
      const verifier = consumeVerifier(callback.state);
      if (!verifier) {
        setPhase('error');
        setErrorMessage('La sesión de inicio con Keycloak caducó — vuelve a intentarlo.');
        return;
      }
      exchangeCodeForTokens(config, callback.code, redirectUri, verifier)
        .then((result) => {
          storeSession(result);
          setIdentity(result);
          setPhase('ready');
          // Limpia `code`/`state` de la URL sin recargar — si el usuario refresca la página después,
          // no debe reenviarse el mismo código de autorización (Keycloak lo rechazaría, de un solo uso).
          window.history.replaceState({}, '', window.location.pathname);
        })
        .catch(() => {
          setPhase('error');
          setErrorMessage('No se pudo completar el inicio de sesión con Keycloak.');
        });
      return;
    }

    setPhase('redirecting');
    void startLogin(config, redirectUri);
  }, []);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!instanceId || !identity) return;
    setSubmitting(true);
    try {
      await remoteAuth.linkKeycloak(instanceId, {
        username,
        password,
        keycloakSub: identity.sub,
      });
      setPhase('linked');
      toast.success('Cuenta vinculada');
    } catch (err) {
      // FR-005/contrato: mensaje genérico, igual que el login — nunca revela si el username existe.
      toast.error(err instanceof Error ? err.message : 'No se pudo vincular la cuenta');
    } finally {
      setSubmitting(false);
    }
  };

  if (!instanceId) {
    return (
      <div className="login-page">
        <div className="login-card">
          <h1>Gastos Familiares</h1>
          <p>Esta página solo está disponible en modo agente.</p>
        </div>
      </div>
    );
  }

  return (
    <div className="login-page">
      <div className="login-card">
        <h1>Gastos Familiares</h1>
        <p className="login-subtitle">Vincular acceso MCP</p>

        {phase === 'checking' && <p>Comprobando tu sesión de Keycloak...</p>}
        {phase === 'redirecting' && <p>Redirigiendo a Keycloak...</p>}
        {phase === 'config-missing' && (
          <p>MCP todavía no está configurado en este despliegue.</p>
        )}
        {phase === 'error' && (
          <>
            <p>{errorMessage}</p>
            <button className="btn btn-secondary" onClick={() => window.location.reload()}>
              Reintentar
            </button>
          </>
        )}
        {phase === 'linked' && <p>Cuenta vinculada — ya puedes usar tu cliente MCP.</p>}

        {phase === 'ready' && identity && (
          <>
            <p>
              Sesión de Keycloak: <strong>{identity.email ?? identity.sub}</strong>
            </p>
            <p>Introduce tus credenciales locales del backoffice para completar la vinculación.</p>
            <form onSubmit={handleSubmit}>
              <div className="form-group">
                <label htmlFor="mcp-link-username">Usuario</label>
                <input
                  id="mcp-link-username"
                  type="text"
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  required
                  autoComplete="username"
                />
              </div>
              <div className="form-group">
                <label htmlFor="mcp-link-password">Contraseña</label>
                <input
                  id="mcp-link-password"
                  type="password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  required
                  autoComplete="current-password"
                />
              </div>
              <button type="submit" className="btn btn-primary btn-block" disabled={submitting}>
                {submitting ? 'Vinculando...' : 'Vincular cuenta'}
              </button>
            </form>
          </>
        )}
      </div>
    </div>
  );
}
