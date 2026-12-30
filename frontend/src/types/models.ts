export interface AuthStatus {
  authRequired: boolean;
  authenticated: boolean;
}

export interface CompanySettings {
  id: number;
  companyName: string;
  orgNumber: string;
  address: string;
  postalCode: string;
  city: string;
  vatReportingPeriod: 'monthly' | 'quarterly' | 'yearly';
  accountingMethod: 'kontantmetoden' | 'fakturametoden';
  paperlessUrl: string;
  paperlessToken: string;
  paperlessInboxTag: string;
  paperlessBookedTag: string;
  vatNumber: string;
  fSkatt: boolean;
  bankgiro: string;
  plusgiro: string;
  bankAccount: string;
  swish: string;
  email: string;
  phone: string;
  nextInvoiceNumber: number;
  defaultPaymentDays: number;
  updatedAt: string;
  paperlessTokenConfigured: boolean;
  paperlessEnvConfigured: boolean;
}

export interface UpdateCompanySettings {
  companyName?: string;
  orgNumber?: string;
  address?: string;
  postalCode?: string;
  city?: string;
  vatReportingPeriod?: 'monthly' | 'quarterly' | 'yearly';
  accountingMethod?: 'kontantmetoden' | 'fakturametoden';
  paperlessUrl?: string;
  paperlessToken?: string;
  paperlessInboxTag?: string;
  paperlessBookedTag?: string;
  vatNumber?: string;
  fSkatt?: boolean;
  bankgiro?: string;
  plusgiro?: string;
  bankAccount?: string;
  swish?: string;
  email?: string;
  phone?: string;
  nextInvoiceNumber?: number;
  defaultPaymentDays?: number;
}

export interface Verifier {
  id: number;
  series: string;
  number: number;
  transactionDate: string;
  registrationDate: string;
  description: string;
  externalReference: string | null;
  fiscalYearId: number | null;
  isLocked: boolean;
  correctedById: number | null;
  paperlessDocId: number | null;
  paperlessDocTitle: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface VerifierSummary extends Verifier {
  totalAmount: number;
  transactionCount: number;
  attachmentCount: number;
  balanced: boolean;
}

export interface NewVerifierLine {
  accountId: number;
  amount: string;
  description?: string | null;
}

export interface CreateVerifierWithTransactions {
  series: string;
  number?: number | null;
  transactionDate: string;
  description: string;
  externalReference?: string | null;
  fiscalYearId?: number | null;
  paperlessDocId?: number | null;
  paperlessDocTitle?: string | null;
  transactions: NewVerifierLine[];
}

export interface UpdateVerifier {
  series?: string;
  number?: number;
  transactionDate?: string;
  description?: string;
  externalReference?: string | null;
  fiscalYearId?: number | null;
  isLocked?: boolean;
  paperlessDocId?: number | null;
  paperlessDocTitle?: string | null;
}

export interface Attachment {
  id: number;
  verifierId: number;
  filename: string;
  contentType: string;
  storagePath: string;
  sizeBytes: number;
  createdAt: string;
}

export const AccountType = {
  Asset: 'Asset',
  Liability: 'Liability',
  Equity: 'Equity',
  Revenue: 'Revenue',
  Expense: 'Expense',
} as const;

export type AccountType = (typeof AccountType)[keyof typeof AccountType];

export interface Account {
  id: number;
  accountNumber: number;
  name: string;
  accountType: AccountType;
  description: string | null;
  active: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface NewAccount {
  accountNumber: number;
  name: string;
  accountType?: AccountType;
  description?: string | null;
}

export interface UpdateAccount {
  name?: string;
  description?: string | null;
  active?: boolean;
}

export interface Transaction {
  id: number;
  verifierId: number;
  accountId: number;
  amount: string;
  description: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface NewTransaction {
  verifierId: number;
  accountId: number;
  amount: string;
  description?: string | null;
}

export interface FiscalYear {
  id: number;
  startDate: string;
  endDate: string;
  description: string;
  isActive: boolean;
  isClosed: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface NewFiscalYear {
  startDate: string;
  endDate: string;
  description: string;
  isActive?: boolean;
}

export interface ClosingAccountItem {
  accountNumber: number;
  accountName: string;
  balance: number;
}

export interface FiscalYearClosingStatus {
  fiscalYear: FiscalYear;
  verifierCount: number;
  unbalancedVerifiers: number;
  openVatAccounts: ClosingAccountItem[];
  unbookedMileageCount: number;
  fixedAssets: ClosingAccountItem[];
  netIncome: number;
  booked8999: number;
  resultAlreadyBooked: boolean;
  equitySubAccounts: ClosingAccountItem[];
}

export interface OpeningBalanceWithAccount {
  id: number;
  fiscalYearId: number;
  accountId: number;
  accountNumber: number;
  accountName: string;
  amount: string;
}

export interface SieImportSummary {
  companyName: string | null;
  fiscalYearId: number | null;
  fiscalYearLabel: string | null;
  importedFiscalYears: number;
  importedAccounts: number;
  importedOpeningBalances: number;
  importedVerifiers: number;
  skippedVerifiers: number;
  importedTransactions: number;
  warnings: string[];
}

export interface BackupRestoreSummary {
  fiscalYears: number;
  verifiers: number;
  attachmentsRestored: number;
}

export interface AccountBalanceItem {
  accountId: number;
  accountNumber: number;
  accountName: string;
  balance: number;
}

export interface BalanceSheet {
  assets: AccountBalanceItem[];
  equity: AccountBalanceItem[];
  liabilities: AccountBalanceItem[];
  totalAssets: number;
  totalEquity: number;
  calculatedResult: number;
  totalLiabilities: number;
  totalEquityAndLiabilities: number;
  isBalanced: boolean;
}

export interface IncomeStatementGroup {
  code: string;
  title: string;
  accounts: AccountBalanceItem[];
  subtotal: number;
}

export interface IncomeStatement {
  groups: IncomeStatementGroup[];
  revenues: AccountBalanceItem[];
  expenses: AccountBalanceItem[];
  totalRevenue: number;
  totalExpenses: number;
  netIncome: number;
}

export interface MonthlyPoint {
  month: string;
  revenue: number;
  expenses: number;
  netIncome: number;
}

export interface GeneralLedgerEntry {
  verifierId: number;
  verifierRef: string;
  transactionDate: string;
  description: string;
  debit: number;
  credit: number;
  runningBalance: number;
}

export interface GeneralLedger {
  accountId: number;
  accountNumber: number;
  accountName: string;
  openingBalance: number;
  entries: GeneralLedgerEntry[];
  totalDebit: number;
  totalCredit: number;
  closingBalance: number;
}

export interface TrialBalanceRow {
  accountId: number;
  accountNumber: number;
  accountName: string;
  openingBalance: number;
  periodDebit: number;
  periodCredit: number;
  periodChange: number;
  closingBalance: number;
}

export interface TrialBalance {
  rows: TrialBalanceRow[];
  totalOpeningBalance: number;
  totalDebit: number;
  totalCredit: number;
  totalClosingBalance: number;
}

export interface VatReport {
  fromDate: string | null;
  toDate: string | null;
  sales25: number;
  sales12: number;
  sales6: number;
  salesExempt: number;
  totalSalesBase: number;
  outgoingVat25: number;
  outgoingVat12: number;
  outgoingVat6: number;
  euGoodsPurchases: number;
  euServicesPurchases: number;
  euReverseChargeVat25: number;
  totalOutgoingVat: number;
  incomingVat: number;
  netVat: number;
}

export interface NeBilagaLine {
  boxCode: string;
  sruCode: string;
  label: string;
  amount: number;
}

export interface NeBilagaReport {
  balanceLines: NeBilagaLine[];
  incomeLines: NeBilagaLine[];
  totalAssets: number;
  totalEquityAndLiabilities: number;
  accountingResult: number;
}

export interface PaperlessTagInfo {
  id: number;
  name: string;
  color: string;
}

export interface PaperlessStatusResponse {
  configured: boolean;
  connected: boolean;
  url: string;
  documentCount: number;
  tags: PaperlessTagInfo[];
  inboxTag: string;
  bookedTag: string;
  error: string | null;
}

export interface PaperlessDocumentItem {
  id: number;
  title: string;
  createdDate: string;
  added: string;
  correspondentName: string | null;
  tagNames: string[];
  originalFileName: string | null;
  archiveSerialNumber: number | null;
  snippet: string | null;
  bookedVerifier: {
    id: number;
    series: string;
    number: number;
  } | null;
  externalUrl: string;
}

export interface PaperlessDocumentsResponse {
  count: number;
  results: PaperlessDocumentItem[];
}

export interface Customer {
  id: number;
  name: string;
  orgNumber: string;
  email: string;
  phone: string;
  address: string;
  postalCode: string;
  city: string;
  country: string;
  reference: string;
  paymentTermsDays: number;
  createdAt: string;
  updatedAt: string;
}

export interface NewCustomer {
  name: string;
  orgNumber?: string;
  email?: string;
  phone?: string;
  address?: string;
  postalCode?: string;
  city?: string;
  country?: string;
  reference?: string;
  paymentTermsDays?: number;
}

export interface InvoiceLine {
  id: number;
  position: number;
  description: string;
  quantity: string;
  unit: string;
  unitPrice: number;
  vatRate: number;
  lineNet: number;
  lineVat: number;
  lineTotal: number;
}

export interface Invoice {
  id: number;
  invoiceNumber: number;
  customerId: number;
  customer: Customer;
  fiscalYearId: number | null;
  issueDate: string;
  dueDate: string;
  paidDate: string | null;
  status: 'draft' | 'sent' | 'paid' | 'cancelled';
  ourReference: string;
  yourReference: string;
  notes: string;
  currency: string;
  subtotal: number;
  vatTotal: number;
  total: number;
  sentVerifierId: number | null;
  paidVerifierId: number | null;
  lines: InvoiceLine[];
  createdAt: string;
  updatedAt: string;
}

export interface InvoiceLineInput {
  description: string;
  quantity: string;
  unit: string;
  unitPrice: string;
  vatRate: number;
}

export interface CreateInvoicePayload {
  customerId: number;
  fiscalYearId?: number | null;
  invoiceNumber?: number | null;
  issueDate: string;
  dueDate: string;
  ourReference?: string;
  yourReference?: string;
  notes?: string;
  lines: InvoiceLineInput[];
}

export interface VerifierTemplateLine {
  id: number;
  templateId: number;
  position: number;
  accountNumber: number;
  side: 'debit' | 'credit';
  amountMode:
    | 'total'
    | 'net_25'
    | 'vat_25'
    | 'net_12'
    | 'vat_12'
    | 'net_6'
    | 'vat_6'
    | 'vat_25_of_total'
    | 'pct_total'
    | 'pct_net_25'
    | 'pct_vat_25'
    | 'fixed'
    | 'remainder';
  fixedAmount: string;
  description: string;
}

export interface VerifierTemplate {
  id: number;
  name: string;
  description: string;
  defaultSeries: string;
  category: string;
  matchKeywords: string;
  usageCount: number;
  lines: VerifierTemplateLine[];
  createdAt: string;
  updatedAt: string;
}

export interface TemplateLineInput {
  accountNumber: number;
  side: 'debit' | 'credit';
  amountMode: VerifierTemplateLine['amountMode'];
  fixedAmount?: string;
  description?: string;
}

export interface UpsertVerifierTemplate {
  name: string;
  description?: string;
  defaultSeries?: string;
  category?: string;
  matchKeywords?: string;
  lines: TemplateLineInput[];
}

export interface AutofillSuggestion {
  series: string;
  transactionDate: string;
  description: string;
  externalReference: string | null;
  detectedTotal: string | null;
  detectedVatRate: number | null;
  matchedTemplateId: number | null;
  matchedTemplateName: string | null;
  matchReason: string;
  confidence: 'high' | 'medium' | 'low';
  lines: NewVerifierLine[];
}

export interface BankRule {
  id: number;
  name: string;
  pattern: string;
  direction: 'any' | 'in' | 'out';
  templateId: number;
  templateName: string;
  descriptionOverride: string;
  priority: number;
  createdAt: string;
}

export interface UpsertBankRule {
  name: string;
  pattern: string;
  direction: 'any' | 'in' | 'out';
  templateId: number;
  descriptionOverride?: string;
  priority?: number;
}

export interface MatchedBankRule {
  ruleId: number | null;
  ruleName: string;
  templateId: number;
  templateName: string;
  descriptionOverride: string;
  isCustomRule: boolean;
}

export interface BankTransactionView {
  id: number;
  bookingDate: string;
  description: string;
  amount: number;
  balance: number | null;
  reference: string;
  ignored: boolean;
  matchedVerifier: {
    id: number;
    series: string;
    number: number;
    description: string;
    exactLink: boolean;
  } | null;
  suggestedRule: MatchedBankRule | null;
}

export interface BankOverview {
  transactions: BankTransactionView[];
  latestBankBalance: number | null;
  ledger1930Balance: number;
  unmatchedCount: number;
}

export interface BankImportSummary {
  imported: number;
  duplicatesSkipped: number;
  totalInFile: number;
}

export interface MileageTrip {
  id: number;
  fiscalYearId: number | null;
  tripDate: string;
  fromLocation: string;
  toLocation: string;
  purpose: string;
  distanceKm: number;
  ratePerMil: number;
  amount: number;
  verifierId: number | null;
  createdAt: string;
}

export interface NewMileageTrip {
  fiscalYearId?: number | null;
  tripDate: string;
  fromLocation: string;
  toLocation: string;
  purpose: string;
  distanceKm: number;
  ratePerMil?: number;
}
