// Mock data for Gastos Familiares prototype
const MEMBERS = [
  { id: 'm1', name: 'David', short: 'D', type: 'adulto', telegram: '@david_g', income: 2400, color: '#c5613a', active: true },
  { id: 'm2', name: 'Loli', short: 'L', type: 'adulto', telegram: '@loli_g', income: 1850, color: '#7a8c5e', active: true },
  { id: 'm3', name: 'Ana', short: 'A', type: 'niño', telegram: '@ana_g', income: 0, color: '#8c6ba8', active: true },
  { id: 'm4', name: 'Marc', short: 'M', type: 'niño', telegram: '', income: 0, color: '#5e7a8c', active: true },
];

const CATEGORIES = [
  { id: 'c1', name: 'Alimentación', parent: null, count: 142, active: true, color: '#7a8c5e' },
  { id: 'c2', name: 'Compra diaria', parent: 'c1', count: 98, active: true, color: '#7a8c5e' },
  { id: 'c3', name: 'Restaurantes', parent: null, count: 34, active: true, color: '#c5613a' },
  { id: 'c4', name: 'Bares y cafetería', parent: 'c3', count: 21, active: true, color: '#c5613a' },
  { id: 'c5', name: 'Transporte', parent: null, count: 28, active: true, color: '#5e7a8c' },
  { id: 'c6', name: 'Combustible', parent: 'c5', count: 18, active: true, color: '#5e7a8c' },
  { id: 'c7', name: 'Ocio', parent: null, count: 19, active: true, color: '#a8745e' },
  { id: 'c8', name: 'Hogar', parent: null, count: 24, active: true, color: '#8c6ba8' },
  { id: 'c9', name: 'Limpieza', parent: 'c8', count: 16, active: true, color: '#8c6ba8' },
  { id: 'c10', name: 'Suministros', parent: null, count: 12, active: true, color: '#b89640' },
  { id: 'c11', name: 'Salud y farmacia', parent: null, count: 9, active: true, color: '#5e9c8a' },
];

const PROVIDERS = [
  { id: 'p1', name: 'Mercadona', type: 'Supermercado', aliases: ['MERCADONA', 'Mercadona S.A.'], locales: 2 },
  { id: 'p2', name: 'Consum', type: 'Supermercado', aliases: ['CONSUM COOP'], locales: 1 },
  { id: 'p3', name: 'Caprabo', type: 'Supermercado', aliases: ['Caprabo'], locales: 1 },
  { id: 'p4', name: 'Bar Casa Pepe', type: 'Bar/Restaurante', aliases: [], locales: 1 },
  { id: 'p5', name: 'Repsol', type: 'Gasolinera', aliases: ['REPSOL S.A.'], locales: 3 },
  { id: 'p6', name: 'Farmacia Sant Jordi', type: 'Farmacia', aliases: [], locales: 1 },
  { id: 'p7', name: 'IKEA', type: 'Hogar', aliases: ['IKEA Iberica S.A.'], locales: 1 },
  { id: 'p8', name: 'El Corte Inglés', type: 'Grandes almacenes', aliases: ['ECI'], locales: 2 },
];

const LOCALES = [
  { id: 'l1', providerId: 'p1', name: 'Mercadona Terrassa Centre', address: 'Carrer del Pare Llaurador, Terrassa', type: 'Supermercado' },
  { id: 'l2', providerId: 'p1', name: 'Mercadona Sant Cugat', address: 'Av. Catalunya 18, Sant Cugat', type: 'Supermercado' },
  { id: 'l3', providerId: 'p2', name: 'Consum Rambla', address: 'Rambla d\'Egara 244, Terrassa', type: 'Supermercado' },
  { id: 'l4', providerId: 'p4', name: 'Bar Casa Pepe', address: 'Plaça Vella 8, Terrassa', type: 'Bar/Restaurante' },
];

const GENERIC_ITEMS = [
  { id: 'g1', name: 'Leche entera', category: 'c2', equiv: 6, origin: 'predefined', active: true },
  { id: 'g2', name: 'Pan de payés', category: 'c2', equiv: 4, origin: 'predefined', active: true },
  { id: 'g3', name: 'Agua mineral embotellada', category: 'c2', equiv: 8, origin: 'predefined', active: true },
  { id: 'g4', name: 'Refresco', category: 'c2', equiv: 11, origin: 'predefined', active: true },
  { id: 'g5', name: 'Aceite de oliva virgen extra', category: 'c2', equiv: 3, origin: 'predefined', active: true },
  { id: 'g6', name: 'Tomate', category: 'c2', equiv: 5, origin: 'predefined', active: true },
  { id: 'g7', name: 'Yogur natural', category: 'c2', equiv: 4, origin: 'predefined', active: true },
  { id: 'g8', name: 'Pollo', category: 'c2', equiv: 3, origin: 'predefined', active: true },
  { id: 'g9', name: 'Detergente lavadora', category: 'c9', equiv: 2, origin: 'predefined', active: true },
  { id: 'g10', name: 'Papel higiénico', category: 'c9', equiv: 3, origin: 'predefined', active: true },
  { id: 'g11', name: 'Plátano', category: 'c2', equiv: 2, origin: 'suggested', active: true },
  { id: 'g12', name: 'Café molido', category: 'c2', equiv: 5, origin: 'predefined', active: true },
];

// --- Tickets generation ---
const STATUSES = ['validated', 'pending', 'rejected', 'voided', 'duplicate'];
function statusLabel(s) {
  return ({
    validated: 'Validado',
    pending: 'Pendiente',
    rejected: 'Rechazado',
    voided: 'Anulado',
    duplicate: 'Duplicado',
  })[s];
}
function statusBadgeClass(s) {
  return ({
    validated: 'badge-ok',
    pending: 'badge-warn',
    rejected: 'badge-danger',
    voided: 'badge-neutral',
    duplicate: 'badge-duplicate',
  })[s];
}

const TICKET_LINES_CASA = [
  { id: 'tl1', text: 'LECHE PASCUAL ENTERA 1L', generic: 'g1', specific: 'Leche Pascual entera 1L', category: 'c2', qty: 6, unit: 1.05, total: 6.30, vat: 4, conf: 'high' },
  { id: 'tl2', text: 'PAN PAYES 500GR', generic: 'g2', specific: 'Pan payés Hacendado 500g', category: 'c2', qty: 1, unit: 1.45, total: 1.45, vat: 4, conf: 'high' },
  { id: 'tl3', text: 'AGUA FONT VELLA 1.5L PK6', generic: 'g3', specific: 'Agua Font Vella pack 6×1.5L', category: 'c2', qty: 2, unit: 3.20, total: 6.40, vat: 10, conf: 'high' },
  { id: 'tl4', text: 'COCA COLA ZERO 2L', generic: 'g4', specific: 'Coca-Cola Zero 2L', category: 'c2', qty: 3, unit: 2.15, total: 6.45, vat: 10, conf: 'high' },
  { id: 'tl5', text: 'AOVE HACENDADO 1L', generic: 'g5', specific: 'Aceite oliva virgen extra Hacendado 1L', category: 'c2', qty: 1, unit: 7.80, total: 7.80, vat: 4, conf: 'high' },
  { id: 'tl6', text: 'TOMATE PERA KG', generic: 'g6', specific: 'Tomate pera granel', category: 'c2', qty: 1.4, unit: 2.49, total: 3.49, vat: 4, conf: 'high' },
  { id: 'tl7', text: 'YOGUR NATURAL PK8', generic: 'g7', specific: 'Yogur natural Hacendado pack 8', category: 'c2', qty: 2, unit: 1.95, total: 3.90, vat: 4, conf: 'high' },
  { id: 'tl8', text: 'PECHUGA POLLO BANDEJA', generic: 'g8', specific: 'Pechuga pollo bandeja 600g', category: 'c2', qty: 1, unit: 5.45, total: 5.45, vat: 10, conf: 'mid' },
  { id: 'tl9', text: 'DETERGENTE COLON 36D', generic: 'g9', specific: 'Detergente Colón 36 dosis', category: 'c9', qty: 1, unit: 9.75, total: 9.75, vat: 21, conf: 'high' },
  { id: 'tl10', text: 'PAPEL HIG SCOTTEX 12', generic: 'g10', specific: 'Papel higiénico Scottex 12 rollos', category: 'c9', qty: 1, unit: 7.85, total: 7.85, vat: 21, conf: 'high' },
  { id: 'tl11', text: 'CAFE MARCILLA NATURAL 250G', generic: 'g12', specific: 'Café Marcilla natural 250g', category: 'c2', qty: 1, unit: 3.60, total: 3.60, vat: 10, conf: 'high' },
  { id: 'tl12', text: 'PLATANO CANARIAS KG', generic: 'g11', specific: 'Plátano de Canarias granel', category: 'c2', qty: 0.85, unit: 2.49, total: 2.12, vat: 4, conf: 'mid' },
];

const TICKETS = [
  {
    id: 't1', date: '2026-05-03', time: '18:42',
    providerId: 'p1', localId: 'l1',
    ticketNum: 'T-3892-04', cashier: 'Caja 4',
    base: 58.94, vatTotal: 5.62, total: 64.56,
    method: 'telegram', status: 'pending',
    registeredBy: 'm1', confidence: 0.87,
    lines: TICKET_LINES_CASA,
    expense: [{ memberId: 'm1', pct: 100, amount: 64.56 }],
    contribution: [{ memberId: 'm1', pct: 100, amount: 64.56 }],
  },
  {
    id: 't2', date: '2026-05-02', time: '13:15',
    providerId: 'p4', localId: 'l4',
    ticketNum: '0034521', cashier: 'Pepe',
    base: 38.18, vatTotal: 3.82, total: 42.00,
    method: 'telegram', status: 'validated',
    registeredBy: 'm2', confidence: 0.91,
    lines: [
      { id: 'tl21', text: 'MENU DEL DIA', specific: 'Menú del día', category: 'c4', qty: 2, unit: 14.50, total: 29.00, vat: 10, conf: 'high' },
      { id: 'tl22', text: 'CAFE CORTADO', specific: 'Café cortado', category: 'c4', qty: 2, unit: 1.40, total: 2.80, vat: 10, conf: 'high' },
      { id: 'tl23', text: 'COPA VINO', specific: 'Copa de vino', category: 'c4', qty: 2, unit: 2.50, total: 5.00, vat: 10, conf: 'high' },
      { id: 'tl24', text: 'AGUA 1L', specific: 'Agua', category: 'c4', qty: 1, unit: 2.20, total: 2.20, vat: 10, conf: 'high' },
      { id: 'tl25', text: 'PROPINA', specific: 'Propina', category: 'c4', qty: 1, unit: 3.00, total: 3.00, vat: 0, conf: 'mid' },
    ],
    expense: [
      { memberId: 'm1', pct: 50, amount: 21.00 },
      { memberId: 'm2', pct: 50, amount: 21.00 },
    ],
    contribution: [{ memberId: 'm2', pct: 100, amount: 42.00 }],
  },
  {
    id: 't3', date: '2026-05-01', time: '11:08',
    providerId: 'p5', localId: null,
    ticketNum: 'R-9821', cashier: '',
    base: 45.79, vatTotal: 9.61, total: 55.40,
    method: 'telegram', status: 'validated',
    registeredBy: 'm1', confidence: 0.95,
    lines: [
      { id: 'tl31', text: 'GASOLINA 95 E5', specific: 'Gasolina 95', category: 'c6', qty: 35.2, unit: 1.574, total: 55.40, vat: 21, conf: 'high' },
    ],
    expense: [{ memberId: 'm1', pct: 100, amount: 55.40 }],
    contribution: [{ memberId: 'm1', pct: 100, amount: 55.40 }],
  },
  {
    id: 't4', date: '2026-04-30', time: '20:34',
    providerId: 'p2', localId: 'l3',
    ticketNum: 'C-2134', cashier: 'Caja 2',
    base: 32.85, vatTotal: 3.12, total: 35.97,
    method: 'telegram', status: 'validated',
    registeredBy: 'm2', confidence: 0.88,
    lines: [],
    expense: [{ memberId: 'm2', pct: 100, amount: 35.97 }],
    contribution: [{ memberId: 'm2', pct: 100, amount: 35.97 }],
  },
  {
    id: 't5', date: '2026-04-29', time: '16:12',
    providerId: 'p1', localId: 'l1',
    ticketNum: 'T-3812-12', cashier: 'Caja 12',
    base: 28.40, vatTotal: 2.84, total: 31.24,
    method: 'telegram', status: 'duplicate',
    registeredBy: 'm1', confidence: 0.84,
    lines: [],
    expense: [{ memberId: 'm1', pct: 100, amount: 31.24 }],
    contribution: [{ memberId: 'm1', pct: 100, amount: 31.24 }],
  },
  {
    id: 't6', date: '2026-04-28', time: '10:22',
    providerId: 'p6', localId: null,
    ticketNum: 'F-0982', cashier: '',
    base: 12.85, vatTotal: 0.51, total: 13.36,
    method: 'web', status: 'validated',
    registeredBy: 'm1', confidence: null,
    lines: [],
    expense: [{ memberId: 'm1', pct: 100, amount: 13.36 }],
    contribution: [{ memberId: 'm1', pct: 100, amount: 13.36 }],
  },
  {
    id: 't7', date: '2026-04-27', time: '18:55',
    providerId: 'p1', localId: 'l1',
    ticketNum: 'T-3782-03', cashier: 'Caja 3',
    base: 73.29, vatTotal: 7.45, total: 80.74,
    method: 'telegram', status: 'validated',
    registeredBy: 'm1', confidence: 0.92,
    lines: [],
    expense: [
      { memberId: 'm1', pct: 60, amount: 48.44 },
      { memberId: 'm2', pct: 40, amount: 32.30 },
    ],
    contribution: [{ memberId: 'm1', pct: 100, amount: 80.74 }],
  },
  {
    id: 't8', date: '2026-04-26', time: '12:30',
    providerId: 'p7', localId: null,
    ticketNum: 'IK-29412', cashier: 'Caja 8',
    base: 156.20, vatTotal: 32.80, total: 189.00,
    method: 'web', status: 'pending',
    registeredBy: 'm2', confidence: 0.79,
    lines: [],
    expense: [{ memberId: 'm2', pct: 100, amount: 189.00 }],
    contribution: [{ memberId: 'm2', pct: 100, amount: 189.00 }],
  },
  {
    id: 't9', date: '2026-04-25', time: '21:08',
    providerId: 'p4', localId: 'l4',
    ticketNum: '0034502', cashier: 'Carmen',
    base: 24.55, vatTotal: 2.45, total: 27.00,
    method: 'telegram', status: 'rejected',
    registeredBy: 'm2', confidence: 0.42,
    lines: [],
    expense: [{ memberId: 'm2', pct: 100, amount: 27.00 }],
    contribution: [{ memberId: 'm2', pct: 100, amount: 27.00 }],
  },
  {
    id: 't10', date: '2026-04-24', time: '17:40',
    providerId: 'p1', localId: 'l2',
    ticketNum: 'SC-9821', cashier: 'Caja 6',
    base: 45.20, vatTotal: 4.15, total: 49.35,
    method: 'telegram', status: 'validated',
    registeredBy: 'm1', confidence: 0.90,
    lines: [],
    expense: [{ memberId: 'm1', pct: 100, amount: 49.35 }],
    contribution: [{ memberId: 'm1', pct: 100, amount: 49.35 }],
  },
  {
    id: 't11', date: '2026-04-22', time: '14:15',
    providerId: null, localId: null,
    ticketNum: '', cashier: '',
    base: 0, vatTotal: 0, total: 18.50,
    method: 'manual', status: 'validated',
    registeredBy: 'm1', confidence: null,
    description: 'Parking centro ciudad',
    lines: [],
    expense: [{ memberId: 'm1', pct: 100, amount: 18.50 }],
    contribution: [{ memberId: 'm1', pct: 100, amount: 18.50 }],
  },
  {
    id: 't12', date: '2026-04-20', time: '11:30',
    providerId: 'p8', localId: null,
    ticketNum: 'ECI-883291', cashier: '',
    base: 82.64, vatTotal: 17.36, total: 100.00,
    method: 'web', status: 'validated',
    registeredBy: 'm2', confidence: null,
    lines: [],
    expense: [
      { memberId: 'm1', pct: 50, amount: 50.00 },
      { memberId: 'm2', pct: 50, amount: 50.00 },
    ],
    contribution: [{ memberId: 'm2', pct: 100, amount: 100.00 }],
  },
];

// Periodic expenses
const PERIODIC = [
  { id: 'pe1', name: 'Alquiler', amount: 950.00, periodicity: 'mensual', nextDate: '2026-06-01', categoryId: 'c8', active: true },
  { id: 'pe2', name: 'Luz (Endesa)', amount: 78.50, periodicity: 'mensual', nextDate: '2026-05-15', categoryId: 'c10', active: true },
  { id: 'pe3', name: 'Internet (Movistar)', amount: 49.99, periodicity: 'mensual', nextDate: '2026-05-12', categoryId: 'c10', active: true },
  { id: 'pe4', name: 'Spotify Family', amount: 17.99, periodicity: 'mensual', nextDate: '2026-05-22', categoryId: 'c7', active: true },
  { id: 'pe5', name: 'Seguro coche', amount: 412.00, periodicity: 'anual', nextDate: '2026-09-10', categoryId: 'c5', active: true },
  { id: 'pe6', name: 'Comunidad', amount: 65.00, periodicity: 'mensual', nextDate: '2026-05-05', categoryId: 'c8', active: true },
];

const fmtEur = (n) => new Intl.NumberFormat('es-ES', { style: 'currency', currency: 'EUR' }).format(n);
const fmtDate = (s) => {
  const [y, m, d] = s.split('-');
  return `${d}/${m}/${y}`;
};
const fmtDateShort = (s) => {
  const [, m, d] = s.split('-');
  return `${d}/${m}`;
};

function getMember(id) { return MEMBERS.find(m => m.id === id); }
function getProvider(id) { return PROVIDERS.find(p => p.id === id); }
function getLocale(id) { return LOCALES.find(l => l.id === id); }
function getCategory(id) { return CATEGORIES.find(c => c.id === id); }
function getGeneric(id) { return GENERIC_ITEMS.find(g => g.id === id); }

Object.assign(window, {
  MEMBERS, CATEGORIES, PROVIDERS, LOCALES, GENERIC_ITEMS, TICKETS, PERIODIC,
  fmtEur, fmtDate, fmtDateShort,
  getMember, getProvider, getLocale, getCategory, getGeneric,
  statusLabel, statusBadgeClass,
});
