import type {
  Account,
  Attachment,
  AuthStatus,
  AutofillSuggestion,
  BackupRestoreSummary,
  BalanceSheet,
  BankImportSummary,
  BankOverview,
  BankRule,
  CompanySettings,
  CreateInvoicePayload,
  CreateVerifierWithTransactions,
  Customer,
  FiscalYear,
  FiscalYearClosingStatus,
  GeneralLedger,
  IncomeStatement,
  Invoice,
  MileageTrip,
  MonthlyPoint,
  NeBilagaReport,
  NewAccount,
  NewCustomer,
  NewFiscalYear,
  NewMileageTrip,
  NewVerifierLine,
  OpeningBalanceWithAccount,
  PaperlessDocumentsResponse,
  PaperlessStatusResponse,
  SieImportSummary,
  Transaction,
  TrialBalance,
  UpdateAccount,
  UpdateCompanySettings,
  UpdateVerifier,
  UpsertBankRule,
  UpsertVerifierTemplate,
  VatReport,
  Verifier,
  VerifierSummary,
  VerifierTemplate,
} from '../types/models';

const API_BASE = '/api';

async function apiFetch<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`${API_BASE}${path}`, {
    credentials: 'include',
    ...init,
  });
  if (!response.ok) {
    const text = await response.text();
    throw new Error(text || `HTTP ${response.status}: ${response.statusText}`);
  }
  if (response.status === 204) {
    return undefined as T;
  }
  return (await response.json()) as T;
}

// ===== Auth & Init =====

export function getAuthStatus(): Promise<AuthStatus> {
  return apiFetch<AuthStatus>('/auth/status');
}

export function login(password: string): Promise<AuthStatus> {
  return apiFetch<AuthStatus>('/auth/login', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ password }),
  });
}

export function logout(): Promise<AuthStatus> {
  return apiFetch<AuthStatus>('/auth/logout', { method: 'POST' });
}

export function initializeDatabase(): Promise<string> {
  return apiFetch<string>('/initialize', { method: 'POST' });
}

// ===== Settings =====

export function getSettings(): Promise<CompanySettings> {
  return apiFetch<CompanySettings>('/settings');
}

export function updateSettings(update: UpdateCompanySettings): Promise<CompanySettings> {
  return apiFetch<CompanySettings>('/settings', {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(update),
  });
}

// ===== Verifiers =====

export function getVerifiers(params?: {
  fiscalYearId?: number;
  series?: string;
  fromDate?: string;
  toDate?: string;
  search?: string;
}): Promise<VerifierSummary[]> {
  const qs = new URLSearchParams();
  if (params?.fiscalYearId) qs.set('fiscal_year_id', String(params.fiscalYearId));
  if (params?.series) qs.set('series', params.series);
  if (params?.fromDate) qs.set('from_date', params.fromDate);
  if (params?.toDate) qs.set('to_date', params.toDate);
  if (params?.search) qs.set('search', params.search);
  const suffix = qs.toString() ? `?${qs.toString()}` : '';
  return apiFetch<VerifierSummary[]>(`/verifiers${suffix}`);
}

export function getVerifier(id: number): Promise<Verifier> {
  return apiFetch<Verifier>(`/verifiers/${id}`);
}

export function createVerifierFull(
  payload: CreateVerifierWithTransactions,
): Promise<{ verifier: Verifier; transactions: Transaction[] }> {
  return apiFetch('/verifiers/full', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function updateVerifier(id: number, update: UpdateVerifier): Promise<Verifier> {
  return apiFetch<Verifier>(`/verifiers/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(update),
  });
}

export function deleteVerifier(id: number): Promise<void> {
  return apiFetch<void>(`/verifiers/${id}`, { method: 'DELETE' });
}

export function reverseVerifier(
  id: number,
  reason?: string,
): Promise<{ verifier: Verifier; transactions: Transaction[] }> {
  return apiFetch(`/verifiers/${id}/reverse`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ reason: reason || null }),
  });
}

export function getNextVerifierNumber(series: string, fiscalYearId?: number): Promise<number> {
  const qs = new URLSearchParams({ series });
  if (fiscalYearId) qs.set('fiscal_year_id', String(fiscalYearId));
  return apiFetch<number>(`/verifiers/next-number?${qs.toString()}`);
}

// ===== Attachments =====

export function getAttachments(verifierId: number): Promise<Attachment[]> {
  return apiFetch<Attachment[]>(`/verifiers/${verifierId}/attachments`);
}

export function uploadAttachment(verifierId: number, file: File): Promise<Attachment> {
  const form = new FormData();
  form.append('file', file);
  return apiFetch<Attachment>(`/verifiers/${verifierId}/attachments`, {
    method: 'POST',
    body: form,
  });
}

export function deleteAttachment(id: number): Promise<void> {
  return apiFetch<void>(`/attachments/${id}`, { method: 'DELETE' });
}

export function attachmentFileUrl(id: number): string {
  return `${API_BASE}/attachments/${id}/file`;
}

// ===== Accounts =====

export function getAccounts(includeInactive = false): Promise<Account[]> {
  const qs = includeInactive ? '?include_inactive=true' : '';
  return apiFetch<Account[]>(`/accounts${qs}`);
}

export function getAccountBalances(fiscalYearId?: number): Promise<Record<string, number>> {
  const qs = fiscalYearId ? `?fiscal_year_id=${fiscalYearId}` : '';
  return apiFetch<Record<string, number>>(`/accounts/balances${qs}`);
}

export function createAccount(account: NewAccount): Promise<Account> {
  return apiFetch<Account>('/accounts', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(account),
  });
}

export function updateAccount(id: number, update: UpdateAccount): Promise<Account> {
  return apiFetch<Account>(`/accounts/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(update),
  });
}

// ===== Transactions =====

export function getTransactionsByVerifier(verifierId: number): Promise<Transaction[]> {
  return apiFetch<Transaction[]>(`/transactions/verifier/${verifierId}`);
}

// ===== Fiscal Years & Opening Balances =====

export function getFiscalYears(): Promise<FiscalYear[]> {
  return apiFetch<FiscalYear[]>('/fiscal-years');
}

export function getActiveFiscalYear(): Promise<FiscalYear | null> {
  return apiFetch<FiscalYear | null>('/fiscal-years/active');
}

export function createFiscalYear(fy: NewFiscalYear): Promise<FiscalYear> {
  return apiFetch<FiscalYear>('/fiscal-years', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(fy),
  });
}

export function setActiveFiscalYear(id: number): Promise<FiscalYear> {
  return apiFetch<FiscalYear>(`/fiscal-years/${id}/activate`, { method: 'POST' });
}

export function closeFiscalYear(id: number): Promise<FiscalYear> {
  return apiFetch<FiscalYear>(`/fiscal-years/${id}/close`, { method: 'POST' });
}

export function carryForwardBalances(
  fromId: number,
  toId: number,
): Promise<{ transferredAccounts: number }> {
  return apiFetch(`/fiscal-years/${fromId}/carry-forward/${toId}`, { method: 'POST' });
}

export function getFiscalYearClosingStatus(id: number): Promise<FiscalYearClosingStatus> {
  return apiFetch<FiscalYearClosingStatus>(`/fiscal-years/${id}/closing-status`);
}

export function bookYearEndResult(id: number): Promise<Verifier> {
  return apiFetch<Verifier>(`/fiscal-years/${id}/book-result`, { method: 'POST' });
}

export function rolloverNewYearEquity(id: number): Promise<Verifier> {
  return apiFetch<Verifier>(`/fiscal-years/${id}/rollover-equity`, { method: 'POST' });
}

export function deleteFiscalYear(id: number): Promise<void> {
  return apiFetch<void>(`/fiscal-years/${id}`, { method: 'DELETE' });
}

export function getOpeningBalances(fiscalYearId: number): Promise<OpeningBalanceWithAccount[]> {
  return apiFetch<OpeningBalanceWithAccount[]>(
    `/opening-balances?fiscal_year_id=${fiscalYearId}`,
  );
}

export function upsertOpeningBalance(payload: {
  fiscalYearId: number;
  accountId: number;
  amount: string;
}): Promise<unknown> {
  return apiFetch('/opening-balances', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function deleteOpeningBalance(id: number): Promise<void> {
  return apiFetch<void>(`/opening-balances/${id}`, { method: 'DELETE' });
}

// ===== SIE4 Import / Export & Backup =====

export function importSieFile(file: File): Promise<SieImportSummary> {
  const formData = new FormData();
  formData.append('file', file);
  return apiFetch<SieImportSummary>('/sie/import', {
    method: 'POST',
    body: formData,
  });
}

export function sieExportUrl(fiscalYearId?: number): string {
  return fiscalYearId
    ? `${API_BASE}/sie/export?fiscal_year_id=${fiscalYearId}`
    : `${API_BASE}/sie/export`;
}

export function backupDownloadUrl(): string {
  return `${API_BASE}/backup`;
}

export function restoreBackupFile(file: File): Promise<BackupRestoreSummary> {
  const formData = new FormData();
  formData.append('file', file);
  return apiFetch<BackupRestoreSummary>('/backup/restore', {
    method: 'POST',
    body: formData,
  });
}

// ===== Reports =====

function reportParams(fiscalYearId?: number, fromDate?: string, toDate?: string): string {
  const qs = new URLSearchParams();
  if (fiscalYearId) qs.set('fiscal_year_id', String(fiscalYearId));
  if (fromDate) qs.set('from_date', fromDate);
  if (toDate) qs.set('to_date', toDate);
  const str = qs.toString();
  return str ? `?${str}` : '';
}

export function getBalanceSheet(fiscalYearId?: number, toDate?: string): Promise<BalanceSheet> {
  return apiFetch<BalanceSheet>(`/reports/balance-sheet${reportParams(fiscalYearId, undefined, toDate)}`);
}

export function getIncomeStatement(
  fiscalYearId?: number,
  fromDate?: string,
  toDate?: string,
): Promise<IncomeStatement> {
  return apiFetch<IncomeStatement>(
    `/reports/income-statement${reportParams(fiscalYearId, fromDate, toDate)}`,
  );
}

export function getMonthlyOverview(fiscalYearId?: number): Promise<MonthlyPoint[]> {
  return apiFetch<MonthlyPoint[]>(`/reports/monthly${reportParams(fiscalYearId)}`);
}

export function getGeneralLedger(
  accountId: number,
  fiscalYearId?: number,
  fromDate?: string,
  toDate?: string,
): Promise<GeneralLedger> {
  return apiFetch<GeneralLedger>(
    `/reports/general-ledger/${accountId}${reportParams(fiscalYearId, fromDate, toDate)}`,
  );
}

export function getTrialBalance(
  fiscalYearId?: number,
  fromDate?: string,
  toDate?: string,
): Promise<TrialBalance> {
  return apiFetch<TrialBalance>(
    `/reports/trial-balance${reportParams(fiscalYearId, fromDate, toDate)}`,
  );
}

export function getVatReport(
  fiscalYearId?: number,
  fromDate?: string,
  toDate?: string,
): Promise<VatReport> {
  return apiFetch<VatReport>(`/reports/vat${reportParams(fiscalYearId, fromDate, toDate)}`);
}

export function getNeBilaga(fiscalYearId?: number): Promise<NeBilagaReport> {
  return apiFetch<NeBilagaReport>(`/reports/ne-bilaga${reportParams(fiscalYearId)}`);
}

export function neSruInfoDownloadUrl(fiscalYearId?: number): string {
  return `${API_BASE}/reports/ne-bilaga/sru/info${reportParams(fiscalYearId)}`;
}

export function neSruBlanketterDownloadUrl(fiscalYearId?: number): string {
  return `${API_BASE}/reports/ne-bilaga/sru/blanketter${reportParams(fiscalYearId)}`;
}

// ===== Paperless-ngx =====

export function getPaperlessStatus(): Promise<PaperlessStatusResponse> {
  return apiFetch<PaperlessStatusResponse>('/paperless/status');
}

export function getPaperlessDocuments(params?: {
  query?: string;
  tag?: string;
  unbookedOnly?: boolean;
  page?: number;
}): Promise<PaperlessDocumentsResponse> {
  const qs = new URLSearchParams();
  if (params?.query) qs.set('query', params.query);
  if (params?.tag) qs.set('tag', params.tag);
  if (params?.unbookedOnly) qs.set('unbooked_only', 'true');
  if (params?.page) qs.set('page', String(params.page));
  const suffix = qs.toString() ? `?${qs.toString()}` : '';
  return apiFetch<PaperlessDocumentsResponse>(`/paperless/documents${suffix}`);
}

export function paperlessThumbUrl(docId: number): string {
  return `${API_BASE}/paperless/documents/${docId}/thumb`;
}

export function paperlessPreviewUrl(docId: number): string {
  return `${API_BASE}/paperless/documents/${docId}/preview`;
}

export function markPaperlessBooked(docId: number): Promise<void> {
  return apiFetch<void>(`/paperless/documents/${docId}/mark-booked`, { method: 'POST' });
}

// ===== Customers & Invoices =====

export function getCustomers(): Promise<Customer[]> {
  return apiFetch<Customer[]>('/customers');
}

export function createCustomer(customer: NewCustomer): Promise<Customer> {
  return apiFetch<Customer>('/customers', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(customer),
  });
}

export function deleteCustomer(id: number): Promise<void> {
  return apiFetch<void>(`/customers/${id}`, { method: 'DELETE' });
}

export function getInvoices(fiscalYearId?: number): Promise<Invoice[]> {
  const qs = fiscalYearId ? `?fiscal_year_id=${fiscalYearId}` : '';
  return apiFetch<Invoice[]>(`/invoices${qs}`);
}

export function getNextInvoiceNumber(): Promise<number> {
  return apiFetch<number>('/invoices/next-number');
}

export function createInvoice(payload: CreateInvoicePayload): Promise<Invoice> {
  return apiFetch<Invoice>('/invoices', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function markInvoiceSent(id: number): Promise<Invoice> {
  return apiFetch<Invoice>(`/invoices/${id}/send`, { method: 'POST' });
}

export function markInvoicePaid(
  id: number,
  payload: { paidDate: string; createVerifier: boolean; bankAccountNumber?: number },
): Promise<Invoice> {
  return apiFetch<Invoice>(`/invoices/${id}/pay`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function cancelInvoice(id: number): Promise<Invoice> {
  return apiFetch<Invoice>(`/invoices/${id}/cancel`, { method: 'POST' });
}

export function deleteInvoice(id: number): Promise<void> {
  return apiFetch<void>(`/invoices/${id}`, { method: 'DELETE' });
}

// ===== Verifier Templates & Paperless Smart Autofill =====

export function getTemplates(): Promise<VerifierTemplate[]> {
  return apiFetch<VerifierTemplate[]>('/templates');
}

export function createTemplate(payload: UpsertVerifierTemplate): Promise<VerifierTemplate> {
  return apiFetch<VerifierTemplate>('/templates', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function updateTemplate(
  id: number,
  payload: UpsertVerifierTemplate,
): Promise<VerifierTemplate> {
  return apiFetch<VerifierTemplate>(`/templates/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function deleteTemplate(id: number): Promise<void> {
  return apiFetch<void>(`/templates/${id}`, { method: 'DELETE' });
}

export function applyTemplate(id: number, amount: string): Promise<NewVerifierLine[]> {
  return apiFetch<NewVerifierLine[]>(`/templates/${id}/apply`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ amount }),
  });
}

export function createTemplateFromVerifier(
  verifierId: number,
  payload: {
    name: string;
    category?: string;
    matchKeywords?: string;
    keepFixedAmounts?: boolean;
  },
): Promise<VerifierTemplate> {
  return apiFetch<VerifierTemplate>(`/templates/from-verifier/${verifierId}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function getPaperlessSuggestion(docId: number): Promise<AutofillSuggestion> {
  return apiFetch<AutofillSuggestion>(`/paperless/documents/${docId}/suggest`);
}

// ===== Skatteverket eSKD XML & VAT Settlement =====

export function vatEskdDownloadUrl(
  fiscalYearId?: number,
  fromDate?: string,
  toDate?: string,
): string {
  return `${API_BASE}/reports/vat/eskd${reportParams(fiscalYearId, fromDate, toDate)}`;
}

export function bookVatSettlement(payload: {
  fiscalYearId: number;
  fromDate?: string;
  toDate?: string;
  bookingDate: string;
}): Promise<Verifier> {
  return apiFetch<Verifier>('/reports/vat/book-settlement', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

// ===== Bank CSV Reconciliation =====

export function getBankOverview(fiscalYearId?: number): Promise<BankOverview> {
  const qs = fiscalYearId ? `?fiscal_year_id=${fiscalYearId}` : '';
  return apiFetch<BankOverview>(`/bank/overview${qs}`);
}

export function importBankCsv(file: File): Promise<BankImportSummary> {
  const form = new FormData();
  form.append('file', file);
  return apiFetch<BankImportSummary>('/bank/import', {
    method: 'POST',
    body: form,
  });
}

export function linkBankVerifier(bankTxId: number, verifierId: number): Promise<void> {
  return apiFetch<void>(`/bank/${bankTxId}/link/${verifierId}`, { method: 'POST' });
}

export function setBankIgnored(bankTxId: number, ignored: boolean): Promise<void> {
  return apiFetch<void>(`/bank/${bankTxId}/ignore`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ ignored }),
  });
}

export function clearBankTransactions(): Promise<void> {
  return apiFetch<void>('/bank', { method: 'DELETE' });
}

export function getBankRules(): Promise<BankRule[]> {
  return apiFetch<BankRule[]>('/bank/rules');
}

export function createBankRule(payload: UpsertBankRule): Promise<BankRule> {
  return apiFetch<BankRule>('/bank/rules', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function updateBankRule(id: number, payload: UpsertBankRule): Promise<BankRule> {
  return apiFetch<BankRule>(`/bank/rules/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function deleteBankRule(id: number): Promise<void> {
  return apiFetch<void>(`/bank/rules/${id}`, { method: 'DELETE' });
}

export function quickBookBankRow(
  bankTxId: number,
  payload: { templateId: number; descriptionOverride?: string; fiscalYearId?: number },
): Promise<Verifier> {
  return apiFetch<Verifier>(`/bank/${bankTxId}/quick-book`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

// ===== Mileage Log (Körjournal) =====

export function getMileageTrips(fiscalYearId?: number): Promise<MileageTrip[]> {
  const qs = fiscalYearId ? `?fiscal_year_id=${fiscalYearId}` : '';
  return apiFetch<MileageTrip[]>(`/mileage${qs}`);
}

export function createMileageTrip(payload: NewMileageTrip): Promise<MileageTrip> {
  return apiFetch<MileageTrip>('/mileage', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function deleteMileageTrip(id: number): Promise<void> {
  return apiFetch<void>(`/mileage/${id}`, { method: 'DELETE' });
}

export function bookMileageTrips(payload: {
  fiscalYearId: number;
  bookingDate: string;
}): Promise<{ verifierId: number; bookedTrips: number; totalAmount: number }> {
  return apiFetch('/mileage/book', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}
