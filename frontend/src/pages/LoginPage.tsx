import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  auth,
  getInstanceId,
  getVersionInfo,
  remoteAuth,
  setRemoteToken,
  setToken,
} from '../api/client';
import type { VersionInfo } from '../api/types';
import toast from 'react-hot-toast';

// specs/033-agent-release-distribution (US3, FR-009): enlace de descarga secundario, solo en el
// build dirigido al Worker (self-hosted no tiene binario del agente que ofrecer). Reutiliza
// `getVersionInfo()` — mismo fetch que la landing (LandingPage.tsx), sin duplicar lógica.
function DownloadLink() {
  const [info, setInfo] = useState<VersionInfo | null>(null);

  useEffect(() => {
    if (import.meta.env.VITE_DEPLOY_TARGET !== 'worker') return;
    getVersionInfo()
      .then(setInfo)
      .catch(() => setInfo(null));
  }, []);

  if (import.meta.env.VITE_DEPLOY_TARGET !== 'worker' || !info || !info.downloads.windows) {
    return null;
  }

  return (
    <p className="login-download-link">
      ¿Necesitas el agente?{' '}
      <a href={info.downloads.windows}>Descargar v{info.version}</a> —{' '}
      <a href="/">más plataformas y ayuda</a>
    </p>
  );
}

export function LoginPage() {
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [loading, setLoading] = useState(false);
  const navigate = useNavigate();

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoading(true);
    try {
      // Modo remoto (specs/017-remote-local-agent + specs/018-agent-ticket-lifecycle, FR-011):
      // la propia URL (`/<InstanceId>/login`) decide qué canal usar, sin ninguna UI distinta.
      const instanceId = getInstanceId();
      const response = instanceId
        ? await remoteAuth.login(instanceId, { username, password })
        : await auth.login({ username, password });
      if (instanceId) {
        setRemoteToken(instanceId, response.token);
      } else {
        setToken(response.token);
      }
      toast.success('Sesión iniciada');
      navigate('/dashboard');
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al iniciar sesión');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="login-page">
      <div className="login-card">
        <h1>Gastos Familiares</h1>
        <p className="login-subtitle">Backoffice</p>
        <form onSubmit={handleSubmit}>
          <div className="form-group">
            <label htmlFor="username">Usuario</label>
            <input
              id="username"
              type="text"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              required
              autoComplete="username"
            />
          </div>
          <div className="form-group">
            <label htmlFor="password">Contraseña</label>
            <input
              id="password"
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              required
              autoComplete="current-password"
            />
          </div>
          <button type="submit" className="btn btn-primary btn-block" disabled={loading}>
            {loading ? 'Iniciando...' : 'Entrar'}
          </button>
        </form>
        <DownloadLink />
      </div>
    </div>
  );
}
