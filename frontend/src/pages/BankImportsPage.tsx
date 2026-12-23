import { useState, useEffect } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  bankStatementImports as importApi,
  banks as bankApi,
  bankAccounts as accountApi,
} from '../api/client';
import type {
  BankStatementImportResponse,
  BankResponse,
  BankAccountResponse,
} from '../api/types';
import PageHeader from '../components/PageHeader';
import { Drawer } from '../components/Drawer';
import Icon from '../components/Icon';
import EmptyState from '../components/EmptyState';
import toast from 'react-hot-toast';

// ── Status badge helper ──────────────────────────────────────────────────────
function statusBadge(status: string) {
  const colors: Record<string, string> = {
    Pending: 'var(--color-warning)',
    Parsing: 'var(--color-info)',
    Parsed: 'var(--color-info)',
    Failed: 'var(--color-error)',
    Reviewed: 'var(--color-success)',
    Imported: 'var(--color-success)',
  };
  const bg = colors[status] ?? 'var(--color-muted)';
  return (
    <span style={{
      display: 'inline-flex', alignItems: 'center', gap: 6,
      padding: '2px 10px', borderRadius: 12, fontSize: 12, fontWeight: 500,
      background: bg, color: '#fff',
    }}>
      <span style={{ width: 6, height: 6, borderRadius: '50%', background: '#fff' }} />
      {status}
    </span>
  );
}

// ── Main component ───────────────────────────────────────────────────────────
export function BankImportsPage() {
  const navigate = useNavigate();
  const [imports, setImports] = useState<BankStatementImportResponse[]>([]);
  const [loading, setLoading] = useState(true);

  // Upload form state
  const [showUpload, setShowUpload] = useState(false);
  const [bankList, setBankList] = useState<BankResponse[]>([]);
  const [accountList, setAccountList] = useState<BankAccountResponse[]>([]);
  const [selectedBankId, setSelectedBankId] = useState<number>(0);
  const [selectedAccountId, setSelectedAccountId] = useState<number>(0);
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [uploading, setUploading] = useState(false);

  // Filter accounts by selected bank
  const filteredAccounts = accountList.filter(a => a.bankId === selectedBankId);

  useEffect(() => { loadImports(); }, []);

  async function loadImports() {
    try {
      const data = await importApi.list();
      setImports(data);
    } catch { toast.error('Error cargando importaciones'); }
    finally { setLoading(false); }
  }

  async function loadFormData() {
    try {
      const [banks, accounts] = await Promise.all([bankApi.getAll(), accountApi.getAll()]);
      setBankList(banks);
      setAccountList(accounts);
    } catch { toast.error('Error cargando datos'); }
  }

  function openUploadDrawer() {
    setSelectedBankId(0);
    setSelectedAccountId(0);
    setSelectedFile(null);
    loadFormData();
    setShowUpload(true);
  }

  async function handleUpload() {
    if (!selectedBankId || !selectedAccountId || !selectedFile) {
      toast.error('Selecciona banco, cuenta y archivo');
      return;
    }
    // Block if bank has no format configured
    const bank = bankList.find(b => b.id === selectedBankId);
    if (bank && !bank.fileHelpersConfig) {
      toast.error('Este banco no tiene formato de extracto configurado. Ve a Bancos → editar → "Aprender formato"');
      return;
    }
    setUploading(true);
    try {
      const result = await importApi.uploadAndParse(selectedBankId, selectedAccountId, selectedFile);
      toast.success(`Importación creada (${result.recordCount} registros)`);
      setShowUpload(false);
      // Navigate to review page
      navigate(`/bank-imports/${result.id}/review`);
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Error al importar');
    } finally { setUploading(false); }
  }

  async function handleDelete(id: number) {
    if (!confirm('¿Eliminar esta importación y sus registros?')) return;
    try {
      await importApi.deleteImport(id);
      toast.success('Importación eliminada');
      loadImports();
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Error al eliminar');
    }
  }

  const breadcrumb = [{ label: 'Bancos' }, { label: 'Importaciones' }];

  return (
    <div className="page">
      <PageHeader title="Importaciones de extractos" breadcrumb={breadcrumb} />

      <div style={{ display: 'flex', justifyContent: 'flex-end', alignItems: 'center', marginBottom: 16 }}>
        <button className="btn btn-primary" onClick={openUploadDrawer}>
          <Icon name="plus" size={16} /> Nueva importación
        </button>
      </div>

      {loading ? (
        <p style={{ color: 'var(--color-muted)' }}>Cargando...</p>
      ) : imports.length === 0 ? (
        <EmptyState
          icon="fileText"
          title="No hay importaciones"
          description="Sube un extracto bancario para empezar"
          action={{ label: 'Nueva importación', onClick: openUploadDrawer }}
        />
      ) : (
        <div className="table-wrap">
        <table className="table">
          <thead>
            <tr>
              <th>Archivo</th>
              <th>Banco</th>
              <th>Cuenta</th>
              <th>Fecha</th>
              <th>Registros</th>
              <th>Estado</th>
              <th></th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {imports.map(imp => (
              <tr key={imp.id}>
                <td style={{ fontWeight: 500 }}>{imp.fileName}</td>
                <td>{imp.bankName || '—'}</td>
                <td style={{ fontFamily: 'monospace', fontSize: 12 }}>{imp.accountNumber || `#${imp.bankAccountId}`}</td>
                <td>{new Date(imp.importDate).toLocaleDateString('es-ES')}</td>
                <td>{imp.recordCount}</td>
                <td>{statusBadge(imp.status)}</td>
                <td>
                  {imp.status === 'Parsed' && (
                    <button
                      className="btn btn-secondary"
                      style={{ fontSize: 12, padding: '4px 12px' }}
                      onClick={() => navigate(`/bank-imports/${imp.id}/review`)}
                    >
                      Revisar
                    </button>
                  )}
                </td>
                <td>
                  {(imp.status === 'Pending' || imp.status === 'Failed' || imp.status === 'Parsed') && (
                    <button
                      className="btn btn-danger"
                      style={{ fontSize: 11, padding: '2px 8px', opacity: 0.7 }}
                      onClick={() => handleDelete(imp.id)}
                      title="Eliminar importación"
                    >
                      ×
                    </button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        </div>
      )}

      {/* Upload Drawer */}
      <Drawer open={showUpload} onClose={() => setShowUpload(false)} title="Nueva importación">
        <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          <label style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
            <span style={{ fontSize: 13, fontWeight: 500 }}>Banco</span>
            <select
              className="form-input"
              value={selectedBankId}
              onChange={e => { setSelectedBankId(Number(e.target.value)); setSelectedAccountId(0); }}
            >
              <option value={0}>Seleccionar banco...</option>
              {bankList.map(b => (
                <option key={b.id} value={b.id}>{b.name}</option>
              ))}
            </select>
          </label>

          <label style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
            <span style={{ fontSize: 13, fontWeight: 500 }}>Cuenta bancaria</span>
            <select
              className="form-input"
              value={selectedAccountId}
              onChange={e => setSelectedAccountId(Number(e.target.value))}
              disabled={!selectedBankId}
            >
              <option value={0}>Seleccionar cuenta...</option>
              {filteredAccounts.map(a => (
                <option key={a.id} value={a.id}>{a.accountNumber || a.alias || `Cuenta ${a.id}`}</option>
              ))}
            </select>
          </label>

          <label style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
            <span style={{ fontSize: 13, fontWeight: 500 }}>Archivo CSV</span>
            <input
              type="file"
              accept=".csv,.txt"
              onChange={e => setSelectedFile(e.target.files?.[0] ?? null)}
              style={{ fontSize: 13 }}
            />
          </label>

          {selectedBankId > 0 && bankList.find(b => b.id === selectedBankId)?.fileHelpersConfig ? (
            <p style={{ fontSize: 12, color: 'var(--color-success)' }}>✓ Formato configurado para este banco</p>
          ) : selectedBankId > 0 ? (
            <p style={{ fontSize: 12, color: 'var(--color-warning)' }}>⚠ Este banco no tiene formato aprendido. Configúralo primero.</p>
          ) : null}

          <button
            className="btn btn-primary"
            onClick={handleUpload}
            disabled={uploading || !selectedBankId || !selectedAccountId || !selectedFile}
          >
            {uploading ? 'Importando...' : 'Importar extracto'}
          </button>
        </div>
      </Drawer>
    </div>
  );
}
