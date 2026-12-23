export interface LoginRequest {
  username: string;
  password: string;
}

export interface LoginResponse {
  token: string;
  username: string;
  role: string;
}

export interface CurrentUserResponse {
  id: number;
  username: string;
  role: string;
}

export interface CategoryResponse {
  id: number;
  name: string;
  description?: string | null;
  parentCategoryId?: number | null;
  parentCategoryName?: string | null;
  isActive: boolean;
}

export interface CreateCategoryRequest {
  name: string;
  description?: string | null;
  parentCategoryId?: number | null;
  isActive: boolean;
}

export interface UpdateCategoryRequest {
  name: string;
  description?: string | null;
  parentCategoryId?: number | null;
  isActive: boolean;
}

export interface ProviderResponse {
  id: number;
  name: string;
  type?: string | null;
  aliases?: string | null;
  isActive: boolean;
}

export interface CreateProviderRequest {
  name: string;
  type?: string | null;
  aliases?: string | null;
  isActive: boolean;
}

export interface UpdateProviderRequest {
  name: string;
  type?: string | null;
  aliases?: string | null;
  isActive: boolean;
}

export interface LocationResponse {
  id: number;
  providerId: number;
  name: string;
  address?: string | null;
  city?: string | null;
  postalCode?: string | null;
  nif?: string | null;
  phone?: string | null;
  email?: string | null;
  website?: string | null;
  type?: string | null;
  isActive: boolean;
}

export interface CreateLocationRequest {
  providerId: number;
  name: string;
  address?: string | null;
  city?: string | null;
  postalCode?: string | null;
  nif?: string | null;
  phone?: string | null;
  email?: string | null;
  website?: string | null;
  type?: string | null;
  isActive: boolean;
}

export interface UpdateLocationRequest {
  name: string;
  address?: string | null;
  city?: string | null;
  postalCode?: string | null;
  nif?: string | null;
  phone?: string | null;
  email?: string | null;
  website?: string | null;
  type?: string | null;
  isActive: boolean;
}

export interface GenericArticleResponse {
  id: number;
  name: string;
  categoryId: number;
  categoryName?: string | null;
  equivalenceCount: number;
  origin: string;
  isActive: boolean;
  code?: string | null;
  vatRate?: number | null;
  keywords?: string | null;
  description?: string | null;
}

export interface CreateGenericArticleRequest {
  name: string;
  categoryId: number;
  origin: string;
  isActive: boolean;
}

export interface UpdateGenericArticleRequest {
  name: string;
  categoryId: number;
  isActive: boolean;
}

export interface EquivalenceResponse {
  id: number;
  specificText: string;
  genericArticleId: number;
}

export interface CreateEquivalenceRequest {
  specificText: string;
  genericArticleId: number;
}

export interface MemberResponse {
  id: number;
  name: string;
  type: string;
  telegramId?: number | null;
  isActive: boolean;
  permissions: string;
  monthlyIncome: number;
  username?: string | null;
  role: string;
  // specs/037-agent-mcp-server: columna heredada, solo con valor real en modo remoto (agente) —
  // `undefined` en modo .NET clásico. specs/061 retiró el único flujo que la escribía
  // (aprovisionamiento en Keycloak), así que ya no cambia para Members nuevos.
  email?: string | null;
  mcpEnabled?: boolean;
  mcpLinked?: boolean;
}

export interface CreateMemberRequest {
  name: string;
  type: string;
  telegramId?: number | null;
  isActive: boolean;
  permissions: string;
  monthlyIncome: number;
  username?: string | null;
  password?: string | null;
  mcpEnabled: boolean;
}

export interface UpdateMemberRequest {
  name: string;
  type: string;
  telegramId?: number | null;
  isActive: boolean;
  permissions: string;
  monthlyIncome: number;
  username?: string | null;
  // El toggle "MCP activado" viaja en el mismo guardado del miembro que `isActive` — ya no tiene
  // su propia ruta `PUT /api/members/{id}/mcp` ni su propio botón "Guardar acceso MCP".
  mcpEnabled: boolean;
}

export interface SetPasswordRequest {
  password: string;
}

// specs/037-agent-mcp-server (T016/T017, `contracts/account-linking-page.md`): el `keycloakSub`
// lo aporta la propia página `/mcp/link` (ya lo tiene de su sesión de Keycloak) — el usuario nunca
// lo escribe.
export interface LinkKeycloakRequest {
  username: string;
  password: string;
  keycloakSub: string;
}

// Ticket types

export type EntryMethod = 'Telegram' | 'Web' | 'Manual' | 'BankStatement';
export type ProcessingStatus = 'Pending' | 'Processing' | 'Completed' | 'Failed';
export type ValidationStatus = 'Pending' | 'Valid' | 'Invalid' | 'NeedsReview';
export type TicketType = 'Gasto' | 'Ingreso';

export interface TicketResponse {
  id: number;
  imagePath?: string | null;
  ticketDate: string;
  receivedDate: string;
  registeredByMemberId: number;
  processingStatus: ProcessingStatus;
  validationStatus: ValidationStatus;
  providerId?: number | null;
  locationId?: number | null;
  ticketNumber?: string | null;
  cashier?: string | null;
  taxBase: number;
  vatTotal: number;
  total: number;
  type: TicketType;
  entryMethod: EntryMethod;
  confidence?: number | null;
  description?: string | null;
  lines: TicketLineResponse[];
}

export const UNIT_OPTIONS = ['U.', 'Kg', 'g', 'L', 'ml', 'm'] as const;
export type UnitOption = typeof UNIT_OPTIONS[number];

export interface TicketLineResponse {
  id: number;
  ticketId: number;
  originalText: string;
  specificArticle?: string | null;
  genericArticle?: string | null;
  category?: string | null;
  quantity: number;
  unit?: string | null;
  unitPrice: number;
  lineTotal: number;
  vatRate: number;
  confidence?: number | null;
  genericArticleCode?: string | null;
  articleType?: string | null;
  hasVatBreakdown?: boolean | null;
  taxBase?: number | null;
  vatAmount?: number | null;
  requiresReview?: boolean | null;
  classificationSource?: string | null;
}

export interface CreateManualExpenseRequest {
  ticketDate: string;
  registeredByMemberId: number;
  providerId?: number | null;
  locationId?: number | null;
  ticketNumber?: string | null;
  cashier?: string | null;
  taxBase: number;
  vatTotal: number;
  total: number;
  description?: string | null;
  lines: CreateTicketLineRequest[];
}

export interface CreateTicketLineRequest {
  originalText: string;
  specificArticle?: string | null;
  genericArticle?: string | null;
  category?: string | null;
  quantity: number;
  unit?: string | null;
  unitPrice: number;
  lineTotal: number;
  vatRate: number;
}

export interface TicketFilterParams {
  fromDate?: string;
  toDate?: string;
  memberId?: number;
}

export interface StatusTransitionRequest {
  status: string;
}

// Ticket detail types

export interface TicketDetailResponse {
  id: number;
  imagePath?: string | null;
  ticketDate: string;
  receivedDate: string;
  registeredByMemberId: number;
  processingStatus: ProcessingStatus;
  validationStatus: ValidationStatus;
  providerId?: number | null;
  locationId?: number | null;
  ticketNumber?: string | null;
  cashier?: string | null;
  taxBase: number;
  vatTotal: number;
  total: number;
  type: TicketType;
  entryMethod: EntryMethod;
  confidence?: number | null;
  description?: string | null;
  lines: TicketLineResponse[];
  expenseSplits: ExpenseSplitResponse[];
  contributionSplits: ContributionSplitResponse[];
}

export interface ExpenseSplitResponse {
  id: number;
  ticketId?: number | null;
  memberId: number;
  percentage: number;
  amount: number;
}

export interface ContributionSplitResponse {
  id: number;
  ticketId?: number | null;
  memberId: number;
  percentage: number;
  amount: number;
}

export interface SaveTicketReviewRequest {
  providerId?: number | null;
  locationId?: number | null;
  ticketNumber?: string | null;
  cashier?: string | null;
  taxBase: number;
  vatTotal: number;
  total: number;
  description?: string | null;
  lines: SaveTicketLineRequest[];
  expenseSplits: ExpenseSplitResponse[];
  contributionSplits: ContributionSplitResponse[];
}

export interface SaveTicketLineRequest {
  id?: number | null;
  originalText: string;
  specificArticle?: string | null;
  genericArticle?: string | null;
  category?: string | null;
  quantity: number;
  unit?: string | null;
  unitPrice: number;
  lineTotal: number;
  vatRate: number;
}

export interface NormalizeRequest {
  specificText: string;
  genericArticleName?: string | null;
}

export interface NormalizeResponse {
  specificText: string;
  genericArticleName?: string | null;
  genericArticleId?: number | null;
  categoryName?: string | null;
  found: boolean;
}

// Periodic Expense types

export interface PeriodicExpenseSplitDto {
  memberId: number;
  percentage: number;
  amount: number;
}

export interface PeriodicExpenseResponse {
  id: number;
  name: string;
  description?: string | null;
  amount: number;
  periodicity: string;
  nextDate: string;
  categoryId: number;
  categoryName?: string | null;
  isActive: boolean;
  expenseSplits: PeriodicExpenseSplitDto[];
  contributionSplits: PeriodicExpenseSplitDto[];
}

export interface CreatePeriodicExpenseRequest {
  name: string;
  description?: string | null;
  amount: number;
  periodicity: string;
  nextDate: string;
  categoryId: number;
  isActive: boolean;
  expenseSplits: PeriodicExpenseSplitDto[];
  contributionSplits: PeriodicExpenseSplitDto[];
}

export interface UpdatePeriodicExpenseRequest {
  name: string;
  description?: string | null;
  amount: number;
  periodicity: string;
  nextDate: string;
  categoryId: number;
  isActive: boolean;
  expenseSplits: PeriodicExpenseSplitDto[];
  contributionSplits: PeriodicExpenseSplitDto[];
}

// ===== Dashboard Types =====

export interface DashboardSummaryResponse {
  totalSpent: number;
  previousPeriodTotal: number | null;
  changePercentage: number | null;
  pendingCount: number;
  validCount: number;
  totalCount: number;
  duplicateCount: number;
  categoryBreakdown: CategoryBreakdownItem[];
  memberSplits: MemberSplitItem[];
  topProducts: TopProductItem[];
  temporalEvolution: TemporalEvolutionItem[];
  providerBreakdown: ProviderBreakdownItem[];
}

export interface CategoryBreakdownItem {
  categoryId: number;
  categoryName: string;
  amount: number;
  percentage: number;
}

export interface MemberSplitItem {
  memberId: number;
  memberName: string;
  contribution: number;
  expense: number;
  balance: number;
}

export interface TopProductItem {
  productName: string;
  totalAmount: number;
  quantity: number;
}

export interface TemporalEvolutionItem {
  date: string;
  amount: number;
}

export interface ProviderBreakdownItem {
  providerId: number;
  providerName: string;
  amount: number;
  percentage: number;
}

// ===== Report Types =====

export type ReportType =
  | 'AportacionVsGasto'
  | 'EvolucionTemporal'
  | 'TopProductos'
  | 'TopCategorias'
  | 'ConsumoArticulo'
  | 'IngresosGastosAhorro'
  | 'EvolucionCategoria'
  | 'ComparacionPrecioArticulo'
  | 'InformeProveedor';

export type TemporalGroupBy = 'Day' | 'Week' | 'Month' | 'Year';

// specs/041-common-report-filters (US1, FR-001): filtro común a cualquier informe — cada página
// declara qué subconjunto de estas claves le aplica (`ReportLayout`'s `supportedFilters`), un
// campo no soportado por el informe activo simplemente no se envía (FR-005).
export interface ReportFilterParams {
  fromDate?: string;
  toDate?: string;
  groupBy?: TemporalGroupBy;
  genericArticleId?: number;
  movementType?: 'Gasto' | 'Ingreso';
  payerMemberId?: number;
  incomeRecipientMemberId?: number;
  expenseBeneficiaryMemberId?: number;
  categoryId?: number;
  productText?: string;
  providerId?: number;
  locationId?: number;
  establishmentType?: string;
  accountId?: number;
  origin?: EntryMethod;
  validationStatus?: ValidationStatus;
  reconciliationStatus?: 'Reconciled' | 'Unreconciled';
}

export interface ChartSeries {
  name: string;
  points: ChartDataPoint[];
}

export interface ChartDataPoint {
  label: string;
  value: number;
}

export interface ReportResponse {
  reportType: string;
  fromDate: string;
  toDate: string;
  chartData: ChartSeries[];
  tableData: Record<string, unknown>[];
  // specs/041-common-report-filters (US1, FR-006): explícito, no inferir de tableData.length.
  hasData: boolean;
}

// specs/041-common-report-filters (US4): propuesta de gasto recurrente, solo lectura.
export type RecurringExpenseStatus = 'Active' | 'PriceChanged' | 'MissingExpected';

export interface RecurringOccurrence {
  ticketId: number;
  date: string;
  amount: number;
}

export interface RecurringExpenseProposal {
  groupKey: string;
  label: string;
  occurrences: RecurringOccurrence[];
  periodicityDays: number;
  variableAmount: boolean;
  status: RecurringExpenseStatus;
}

// specs/042-personal-price-index (US1): precio unitario normalizado de una compra concreta — no
// su importe de línea.
export interface PricePoint {
  ticketId: number;
  date: string;
  unitPriceNormalized: number;
  unitFamily: string; // "Kg" | "L" | "m" | "U."
  providerId: number | null;
}

export interface ArticlePriceEvolution {
  genericArticleId: number;
  points: PricePoint[];
  minPrice: number | null;
  avgPrice: number | null;
  maxPrice: number | null;
  lastPrice: number | null;
  // FR-003: nº de líneas de ese artículo en el rango que no se pudieron normalizar.
  excludedLinesCount: number;
}

// specs/042-personal-price-index (US2): cuánto del cambio de gasto entre dos periodos se explica
// por precio y cuánto por cantidad (research.md Decisión 2, método del punto medio).
export interface ArticleSpendDecomposition {
  genericArticleId: number;
  spendPeriod1: number;
  spendPeriod2: number;
  priceEffect: number;
  quantityEffect: number;
  // true si el artículo solo tiene datos válidos en uno de los dos periodos (o en ninguno).
  habitsOnly: boolean;
}

export interface CategorySpendDecomposition {
  categoryId: number;
  spendPeriod1: number;
  spendPeriod2: number;
  priceEffect: number;
  quantityEffect: number;
  habitsEffect: number;
  articles: ArticleSpendDecomposition[];
}

// specs/042-personal-price-index (US3): periodo base fijo del IPC personal.
export interface PriceIndexSettings {
  baseFromDate: string | null;
  baseToDate: string | null;
}

export interface BasketSubstitution {
  fromArticleId: number;
  toArticleId: number;
  effectiveDate: string;
}

export interface IndexContributor {
  genericArticleId: number;
  label: string;
  baseWeight: number;
  contributionToChange: number;
  substitution: BasketSubstitution | null;
}

export interface PersonalPriceIndex {
  baseFromDate: string;
  baseToDate: string;
  periodFrom: string;
  periodTo: string;
  indexValue: number;
  contributors: IndexContributor[];
}

// specs/042-personal-price-index (US4): precio normalizado del mismo artículo comparado entre
// establecimientos — mejora la comparación sin normalizar de specs/041 (que sigue existiendo).
export interface EstablishmentPrice {
  label: string;
  unitPriceNormalized: number;
  unitFamily: string;
  occurrences: number;
}

export interface EstablishmentPriceComparison {
  genericArticleId: number;
  establishments: EstablishmentPrice[];
  excludedLinesCount: number;
}

// ===== Settings Types =====

export interface SettingItem {
  key: string;
  value: string;
  updatedAt?: string | null;
}

export interface SettingsResponse {
  settings: SettingItem[];
}

export interface UpdateSettingsRequest {
  settings: SettingItem[];
}

// ===== Backup Types =====

export interface BackupInfoDto {
  filename: string;
  date: string;
  sizeBytes: number;
  dbSize?: number | null;
  imageCount?: number | null;
}

export interface BackupListResponse {
  backups: BackupInfoDto[];
}

export interface BackupSettingsDto {
  enabled: boolean;
  cronExpression: string;
  directory: string;
  retentionDays: number;
  /** Telegram chat/channel id to upload each scheduled backup to. Null/empty disables it. */
  telegramChannelId?: string | null;
}

export interface BackupStatusResponse {
  lastBackupDate?: string | null;
  lastSuccess?: boolean | null;
  lastError?: string | null;
}

export interface UpdateBackupSettingsRequest {
  enabled: boolean;
  cronExpression: string;
  directory: string;
  retentionDays: number;
  telegramChannelId?: string | null;
}

export interface TriggerBackupResponse {
  filename: string;
  message: string;
}

// ===== Seed Types =====

export interface SeedStatusResponse {
  baseLoaded: boolean;
  demoLoaded: boolean;
}

export interface SeedLoadResponse {
  inserted: Record<string, number>;
}

export interface SeedResetResponse {
  backup: string;
}

// ===== Bank Types =====

export interface BankResponse {
  id: number;
  name: string;
  swiftCode?: string | null;
  fileHelpersConfig?: string | null;
  isActive: boolean;
}

export interface CreateBankRequest {
  name: string;
  swiftCode?: string | null;
  isActive: boolean;
}

export interface UpdateBankRequest {
  name: string;
  swiftCode?: string | null;
  fileHelpersConfig?: string | null;
  isActive: boolean;
}

export interface BankAccountResponse {
  id: number;
  bankId: number;
  accountNumber?: string | null;
  alias?: string | null;
  currency?: string | null;
  isActive: boolean;
  initialBalance: number;
  initialBalanceDate?: string | null;
  memberIds: number[];
}

export interface CreateBankAccountRequest {
  bankId: number;
  accountNumber?: string | null;
  alias?: string | null;
  currency?: string | null;
  isActive: boolean;
  initialBalance: number;
  initialBalanceDate?: string | null;
  memberIds: number[];
}

export interface UpdateBankAccountRequest {
  accountNumber?: string | null;
  alias?: string | null;
  currency?: string | null;
  isActive: boolean;
  initialBalance: number;
  initialBalanceDate?: string | null;
}

export interface BankAccountBalanceResponse {
  bankAccountId: number;
  initialBalance: number;
  initialBalanceDate?: string | null;
  movementsSum: number;
  currentBalance: number;
}

export interface UpdateBankAccountMembersRequest {
  memberIds: number[];
}

// ===== Bank Statement Import Types =====

export interface BankStatementImportResponse {
  id: number;
  bankAccountId: number;
  fileName: string;
  importDate: string;
  status: string;
  recordCount: number;
  bankName?: string | null;
  accountNumber?: string | null;
}

export interface BankStatementRecordResponse {
  id: number;
  bankStatementImportId: number;
  transactionDate: string;
  valueDate: string | null;
  description: string | null;
  amount: number;
  balance: number | null;
  status: string;
  importHash: string | null;
}

// ===== Bank Statement Import Review Types =====

export interface ImportReviewResponse {
  importId: number;
  bankName: string;
  accountNumber: string | null;
  records: ImportReviewRecord[];
  accountMembers: ImportReviewMember[];
  /** Member who uploaded this import — the default recipient for income records left unassigned. */
  importedByMemberId: number | null;
}

export interface ImportReviewRecord {
  id: number;
  transactionDate: string;
  description: string | null;
  amount: number;
  balance: number | null;
  status: string;
  isDuplicate: boolean;
  duplicateOfRecordId: number | null;
  /** True when amount >= 0 (nómina, bizum recibido, transferencia entrante, etc). */
  isIncome: boolean;
}

export interface ImportReviewMember {
  memberId: number;
  name: string;
}

export interface ConfirmImportRequest {
  confirmedRecordIds: number[];
  rejectedRecordIds: number[];
  /** For confirmed income records, which member the money belongs to. Records not present here fall back to an equal split. */
  incomeRecipientMemberIds: Record<number, number>;
}

export interface ConfirmImportResponse {
  ticketsCreated: number;
  duplicatesSkipped: number;
  rejected: number;
}

// ===== Service Catalog Types =====

export interface ServiceCatalogEntry {
  id: string;
  name: string;
  model: string;
  baseUrl: string;
  /** "Http" (default, API-key based) or "Cli" (local non-interactive AI CLI, no API key). */
  kind: 'Http' | 'Cli';
  /** Executable name/path for kind === 'Cli' (e.g. "claude"). Empty for Http providers. */
  command: string;
}

// ===== Release/Distribution Types (specs/033-agent-release-distribution) =====

/**
 * Forma exacta de GET /version.json — ver contracts/version-manifest.md. Cada plataforma es
 * opcional: una plataforma sin binario publicado en el release actual (p. ej. macOS Intel,
 * fuera del release mientras el runner macos-13 de GitHub siga con colas largas — ver
 * agent-build.yml) simplemente no aparece, no se representa como enlace roto.
 */
export interface VersionInfo {
  version: string;
  publishedAt: string;
  downloads: Partial<{
    windows: string;
    linux: string;
    macosIntel: string;
    macosAppleSilicon: string;
  }>;
}

// ===== Prompts MCP estándar (specs/043-mcp-standard-prompts) =====

export interface PromptArgumentDef {
  name: string;
  description?: string | null;
  required: boolean;
}

export interface McpPrompt {
  id: number;
  name: string;
  description?: string | null;
  content: string;
  arguments: PromptArgumentDef[];
  isPublic: boolean;
  isFactory: boolean;
  /** decide si el backoffice ofrece el botón "Restaurar" (FR-010a). */
  hasFactoryOriginal: boolean;
}

export interface PromptInput {
  name: string;
  description?: string | null;
  content: string;
  arguments: PromptArgumentDef[];
}
