import type {
    AdminUserRecord,
    AuditLog,
    AuthResponse,
    BankDeposit,
    ChatMessage,
    ConversationView,
    Currency,
    CurrencyTreasurySummary,
    DepositBankInstruction,
    ExchangeRate,
    ExchangeRateRevision,
    FriendRequestView,
    FriendView,
    Friendship,
    FxQuote,
    LedgerTransactionKind,
    NotificationsResponse,
    Paginator,
    PaymentRequest,
    Permission,
    ReconciliationReport,
    Role,
    SavingsAccountView,
    SavingsAccrualSummary,
    SavingsInterestPayout,
    SavingsPlan,
    SavingsPlanCurrencyMinimum,
    SavingsPlanView,
    StatementEntryRow,
    SupportTicket,
    SupportTicketDetail,
    SupportTicketMessage,
    TicketPriority,
    TicketStatus,
    TransactionReceipt,
    Transfer,
    TransferQuote,
    UserBankAccount,
    UserNotification,
    UserSummary,
    WalletSettingRevision,
    WalletSettings,
    WalletSummary,
    WithdrawalRequest,
} from '../types/wallet';

const TOKEN_STORAGE_KEY = 'sahl-auth-token';

export function getStoredToken(): string | null {
    if (typeof window === 'undefined') {
        return null;
    }
    try {
        return window.localStorage.getItem(TOKEN_STORAGE_KEY);
    } catch {
        return null;
    }
}

export function setStoredToken(token: string): void {
    if (typeof window === 'undefined') {
        return;
    }
    try {
        window.localStorage.setItem(TOKEN_STORAGE_KEY, token);
    } catch {
        // Ignore storage errors in restricted browser contexts
    }
}

export function clearStoredToken(): void {
    if (typeof window === 'undefined') {
        return;
    }
    try {
        window.localStorage.removeItem(TOKEN_STORAGE_KEY);
    } catch {
        // Ignore storage errors
    }
}

export function newIdempotencyKey(): string {
    if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
        return crypto.randomUUID();
    }
    return `idem-${Date.now()}-${Math.random().toString(36).slice(2, 11)}`;
}

export class ApiError extends Error {
    public readonly status: number;
    public readonly code: string | null;
    public readonly fieldErrors: Record<string, string[]>;

    constructor(
        status: number,
        message: string,
        code: string | null = null,
        fieldErrors: Record<string, string[]> = {},
    ) {
        super(message);
        this.name = 'ApiError';
        this.status = status;
        this.code = code;
        this.fieldErrors = fieldErrors;
    }
}

interface RequestOptions {
    method?: string;
    body?: unknown;
    query?: Record<string, string | number | boolean | undefined | null>;
    token?: string | null;
    idempotencyKey?: string;
}

function buildUrl(path: string, query?: RequestOptions['query']): string {
    if (!query) {
        return path;
    }
    const params = new URLSearchParams();
    for (const [k, v] of Object.entries(query)) {
        if (v !== undefined && v !== null && v !== '') {
            params.set(k, String(v));
        }
    }
    const qs = params.toString();
    return qs ? `${path}?${qs}` : path;
}

async function parseError(res: Response): Promise<ApiError> {
    let rawText = '';
    try {
        rawText = await res.text();
        if (rawText) {
            const parsed = JSON.parse(rawText) as {
                error?: unknown;
                message?: unknown;
                errors?: Record<string, string[] | string>;
            };
            const fieldErrors: Record<string, string[]> = {};
            if (parsed.errors && typeof parsed.errors === 'object') {
                for (const [field, val] of Object.entries(parsed.errors)) {
                    fieldErrors[field] = Array.isArray(val) ? val.map(String) : [String(val)];
                }
            }
            const firstFieldMsg = Object.values(fieldErrors).flat()[0];
            const message =
                typeof parsed.message === 'string' && parsed.message.trim()
                    ? parsed.message
                    : (firstFieldMsg ?? `Request failed (${res.status})`);
            const code = typeof parsed.error === 'string' ? parsed.error : null;
            return new ApiError(res.status, message, code, fieldErrors);
        }
    } catch {
        // Fallback if body is not valid JSON
    }
    return new ApiError(res.status, rawText || `Request failed (${res.status})`);
}

export async function apiRequest<T>(path: string, options: RequestOptions = {}): Promise<T> {
    const method = options.method ?? 'GET';
    const token = options.token !== undefined ? options.token : getStoredToken();
    const headers: Record<string, string> = {
        Accept: 'application/json',
    };

    if (token) {
        headers['Authorization'] = `Bearer ${token}`;
    }
    if (options.idempotencyKey) {
        headers['Idempotency-Key'] = options.idempotencyKey;
    }

    let bodyPayload: BodyInit | undefined;
    if (options.body instanceof FormData) {
        bodyPayload = options.body;
    } else if (options.body !== undefined) {
        headers['Content-Type'] = 'application/json';
        bodyPayload = JSON.stringify(options.body);
    }

    const res = await fetch(buildUrl(path, options.query), {
        method,
        headers,
        body: bodyPayload,
    });

    if (!res.ok) {
        throw await parseError(res);
    }

    if (res.status === 204) {
        return undefined as T;
    }

    const text = await res.text();
    if (!text) {
        return undefined as T;
    }
    return JSON.parse(text) as T;
}

export async function apiFetchBlob(path: string): Promise<{ blob: Blob; contentType: string }> {
    const token = getStoredToken();
    const headers: Record<string, string> = {};
    if (token) {
        headers['Authorization'] = `Bearer ${token}`;
    }

    const res = await fetch(path, { method: 'GET', headers });
    if (!res.ok) {
        throw await parseError(res);
    }

    const blob = await res.blob();
    const contentType = res.headers.get('content-type') ?? blob.type ?? 'application/octet-stream';
    return { blob, contentType };
}

export async function apiDownload(path: string, fallbackFilename: string): Promise<void> {
    const token = getStoredToken();
    const headers: Record<string, string> = {};
    if (token) {
        headers['Authorization'] = `Bearer ${token}`;
    }

    const res = await fetch(path, { method: 'GET', headers });
    if (!res.ok) {
        throw await parseError(res);
    }

    const blob = await res.blob();
    const disposition = res.headers.get('content-disposition') ?? '';
    const match = /filename="?([^";]+)"?/i.exec(disposition);
    const filename = match?.[1] ?? fallbackFilename;

    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1500);
}

export const authApi = {
    register: (payload: {
        name: string;
        username: string;
        email: string;
        mobile: string;
        default_currency: string;
        password: string;
        password_confirmation: string;
        device_name?: string;
    }) => apiRequest<AuthResponse>('/api/v1/auth/register', { method: 'POST', body: payload }),

    login: (payload: { identifier: string; password: string; device_name?: string }) =>
        apiRequest<AuthResponse>('/api/v1/auth/login', { method: 'POST', body: payload }),

    logout: () => apiRequest<{ message: string }>('/api/v1/auth/logout', { method: 'POST' }),

    logoutOtherDevices: () => apiRequest<{ message: string }>('/api/v1/auth/logout-other-devices', { method: 'POST' }),

    resendVerification: () => apiRequest<{ message: string }>('/api/v1/auth/email/resend', { method: 'POST' }),

    verifyEmail: (code: string) =>
        apiRequest<{ message: string; user: UserSummary }>('/api/v1/auth/email/verify', {
            method: 'POST',
            body: { code },
        }),

    forgotPassword: (email: string) =>
        apiRequest<{ message: string }>('/api/v1/auth/forgot-password', {
            method: 'POST',
            body: { email },
        }),

    resetPassword: (payload: { email: string; token: string; password: string; password_confirmation: string }) =>
        apiRequest<{ message: string }>('/api/v1/auth/reset-password', { method: 'POST', body: payload }),

    me: () => apiRequest<{ user: UserSummary }>('/api/v1/me'),

    updateProfile: (payload: { name?: string; locale?: 'en' | 'ar'; theme?: 'light' | 'dark' | 'system' }) =>
        apiRequest<{ user: UserSummary }>('/api/v1/me', { method: 'PATCH', body: payload }),

    updatePassword: (payload: { current_password: string; password: string; password_confirmation: string }) =>
        apiRequest<{ message: string }>('/api/v1/me/password', { method: 'PUT', body: payload }),

    setPin: (payload: { current_password: string; pin: string }) =>
        apiRequest<{ message: string }>('/api/v1/me/pin', { method: 'PUT', body: payload }),

    deactivate: (payload: { password: string; pin?: string }) =>
        apiRequest<{ message: string }>('/api/v1/me/deactivate', { method: 'POST', body: payload }),
};

export const ledgerApi = {
    currencies: () => apiRequest<{ currencies: Currency[]; exchange_rates: ExchangeRate[] }>('/api/v1/currencies'),

    quoteFx: (from: string, to: string, amount_minor: number) =>
        apiRequest<{ quote: FxQuote }>('/api/v1/fx/quote', {
            query: { from, to, amount_minor },
        }),
};

export const walletApi = {
    summary: () => apiRequest<{ wallet: WalletSummary }>('/api/v1/wallet/summary'),

    depositInstructions: () =>
        apiRequest<{ deposit_bank_accounts: DepositBankInstruction[] }>('/api/v1/wallet/deposit-instructions'),

    transactions: (params?: { kind?: LedgerTransactionKind | ''; limit?: number; offset?: number }) =>
        apiRequest<{ transactions: StatementEntryRow[] }>('/api/v1/wallet/transactions', {
            query: {
                kind: params?.kind || undefined,
                limit: params?.limit ?? 50,
                offset: params?.offset ?? 0,
            },
        }),

    transactionReceipt: (id: number) =>
        apiRequest<{ receipt: TransactionReceipt }>(`/api/v1/wallet/transactions/${id}/receipt`),

    downloadCsvStatement: (from?: string, to?: string) =>
        apiDownload(buildUrl('/api/v1/wallet/statements/csv', { from, to }), 'wallet-statement.csv'),

    bankAccounts: () => apiRequest<{ bank_accounts: UserBankAccount[] }>('/api/v1/wallet/bank-accounts'),

    createBankAccount: (payload: {
        bank_name: string;
        account_holder_name: string;
        account_number: string;
        iban?: string;
        currency: string;
        is_default?: boolean;
    }) =>
        apiRequest<{ bank_account: UserBankAccount }>('/api/v1/wallet/bank-accounts', {
            method: 'POST',
            body: payload,
        }),

    deleteBankAccount: (id: number) => apiRequest<void>(`/api/v1/wallet/bank-accounts/${id}`, { method: 'DELETE' }),

    deposits: () => apiRequest<Paginator<BankDeposit>>('/api/v1/wallet/deposits'),

    submitDeposit: (formData: FormData) =>
        apiRequest<{ deposit: BankDeposit }>('/api/v1/wallet/deposits', {
            method: 'POST',
            body: formData,
        }),

    downloadDepositReceipt: (id: number) =>
        apiDownload(`/api/v1/wallet/deposits/${id}/receipt`, `deposit-receipt-${id}`),

    transfers: () => apiRequest<Paginator<Transfer>>('/api/v1/wallet/transfers'),

    quoteTransfer: (payload: { recipient: string; amount_minor: number }) =>
        apiRequest<{ quote: TransferQuote }>('/api/v1/wallet/transfers/quote', {
            method: 'POST',
            body: payload,
        }),

    executeTransfer: (payload: {
        recipient: string;
        amount_minor: number;
        pin: string;
        idempotency_key: string;
        expected_rate?: string | number;
        note?: string;
    }) =>
        apiRequest<{ transfer: Transfer }>('/api/v1/wallet/transfers', {
            method: 'POST',
            body: payload,
            idempotencyKey: payload.idempotency_key,
        }),

    withdrawals: () => apiRequest<Paginator<WithdrawalRequest>>('/api/v1/wallet/withdrawals'),

    requestWithdrawal: (payload: {
        amount_minor: number;
        bank_account_id?: number;
        bank_name?: string;
        account_holder_name?: string;
        account_number?: string;
        iban?: string;
        pin: string;
        idempotency_key: string;
    }) =>
        apiRequest<{ withdrawal: WithdrawalRequest }>('/api/v1/wallet/withdrawals', {
            method: 'POST',
            body: payload,
            idempotencyKey: payload.idempotency_key,
        }),

    cancelWithdrawal: (id: number) =>
        apiRequest<{ withdrawal: WithdrawalRequest }>(`/api/v1/wallet/withdrawals/${id}/cancel`, {
            method: 'POST',
        }),
};

export const savingsApi = {
    plans: () => apiRequest<{ plans: SavingsPlanView[] }>('/api/v1/savings/plans'),

    accounts: () => apiRequest<{ accounts: SavingsAccountView[] }>('/api/v1/savings/accounts'),

    showAccount: (id: number) => apiRequest<{ account: SavingsAccountView }>(`/api/v1/savings/accounts/${id}`),

    accountPayouts: (id: number) =>
        apiRequest<Paginator<SavingsInterestPayout>>(`/api/v1/savings/accounts/${id}/payouts`),

    openAccount: (payload: {
        savings_plan_id: number;
        name: string;
        initial_deposit_minor?: number;
        idempotency_key: string;
    }) =>
        apiRequest<{ account: SavingsAccountView }>('/api/v1/savings/accounts', {
            method: 'POST',
            body: payload,
            idempotencyKey: payload.idempotency_key,
        }),

    fundAccount: (id: number, amount_minor: number, idempotency_key: string) =>
        apiRequest<{ account: SavingsAccountView }>(`/api/v1/savings/accounts/${id}/fund`, {
            method: 'POST',
            body: { amount_minor, idempotency_key },
            idempotencyKey: idempotency_key,
        }),

    withdrawAccount: (id: number, amount_minor: number, idempotency_key: string) =>
        apiRequest<{ account: SavingsAccountView }>(`/api/v1/savings/accounts/${id}/withdraw`, {
            method: 'POST',
            body: { amount_minor, idempotency_key },
            idempotencyKey: idempotency_key,
        }),

    closeAccount: (id: number) =>
        apiRequest<{ account: SavingsAccountView }>(`/api/v1/savings/accounts/${id}/close`, {
            method: 'POST',
        }),
};

export const socialApi = {
    friends: () => apiRequest<{ friends: FriendView[] }>('/api/v1/friends'),

    friendRequests: () =>
        apiRequest<{ incoming: FriendRequestView[]; outgoing: FriendRequestView[] }>('/api/v1/friends/requests'),

    sendFriendRequest: (identifier: string) =>
        apiRequest<{ friendship: Friendship }>('/api/v1/friends/requests', {
            method: 'POST',
            body: { identifier },
        }),

    acceptFriendRequest: (id: number) =>
        apiRequest<{ friendship: Friendship; conversation: { id: number } }>(`/api/v1/friends/requests/${id}/accept`, {
            method: 'POST',
        }),

    declineFriendRequest: (id: number) =>
        apiRequest<{ friendship: Friendship }>(`/api/v1/friends/requests/${id}/decline`, {
            method: 'POST',
        }),

    removeFriend: (userId: number) => apiRequest<void>(`/api/v1/friends/${userId}`, { method: 'DELETE' }),

    blockUser: (userId: number) =>
        apiRequest<{ friendship: Friendship }>(`/api/v1/friends/${userId}/block`, { method: 'POST' }),

    unblockUser: (userId: number) => apiRequest<void>(`/api/v1/friends/${userId}/block`, { method: 'DELETE' }),

    conversations: () => apiRequest<{ conversations: ConversationView[] }>('/api/v1/conversations'),

    messages: (conversationId: number) =>
        apiRequest<Paginator<ChatMessage>>(`/api/v1/conversations/${conversationId}/messages`),

    sendMessage: (conversationId: number, body: string) =>
        apiRequest<{ message: ChatMessage }>(`/api/v1/conversations/${conversationId}/messages`, {
            method: 'POST',
            body: { body },
        }),

    markConversationRead: (conversationId: number) =>
        apiRequest<void>(`/api/v1/conversations/${conversationId}/read`, { method: 'POST' }),

    createPaymentRequest: (
        conversationId: number,
        payload: { amount_minor: number; note?: string; expires_in_hours?: number },
    ) =>
        apiRequest<{ payment_request: PaymentRequest; message: ChatMessage }>(
            `/api/v1/conversations/${conversationId}/payment-requests`,
            { method: 'POST', body: payload },
        ),

    paymentRequests: () => apiRequest<Paginator<PaymentRequest>>('/api/v1/payment-requests'),

    payPaymentRequest: (
        id: number,
        payload: { pin: string; idempotency_key: string; expected_rate?: string | number },
    ) =>
        apiRequest<{ payment_request: PaymentRequest; transfer: Transfer }>(`/api/v1/payment-requests/${id}/pay`, {
            method: 'POST',
            body: payload,
            idempotencyKey: payload.idempotency_key,
        }),

    declinePaymentRequest: (id: number) =>
        apiRequest<{ payment_request: PaymentRequest }>(`/api/v1/payment-requests/${id}/decline`, {
            method: 'POST',
        }),

    cancelPaymentRequest: (id: number) =>
        apiRequest<{ payment_request: PaymentRequest }>(`/api/v1/payment-requests/${id}/cancel`, {
            method: 'POST',
        }),
};

export const notificationsApi = {
    list: (unreadOnly = false) =>
        apiRequest<NotificationsResponse>('/api/v1/notifications', {
            query: unreadOnly ? { unread_only: true } : undefined,
        }),

    markRead: (id: number) =>
        apiRequest<{ notification: UserNotification }>(`/api/v1/notifications/${id}/read`, {
            method: 'POST',
        }),

    markAllRead: () =>
        apiRequest<{ unread_count: number }>('/api/v1/notifications/read-all', {
            method: 'POST',
        }),
};

export const supportApi = {
    tickets: () => apiRequest<Paginator<SupportTicket>>('/api/v1/support/tickets'),

    createTicket: (formData: FormData) =>
        apiRequest<{ ticket: SupportTicketDetail }>('/api/v1/support/tickets', {
            method: 'POST',
            body: formData,
        }),

    showTicket: (id: number) => apiRequest<{ ticket: SupportTicketDetail }>(`/api/v1/support/tickets/${id}`),

    replyTicket: (id: number, formData: FormData) =>
        apiRequest<{ message: SupportTicketMessage }>(`/api/v1/support/tickets/${id}/messages`, {
            method: 'POST',
            body: formData,
        }),

    closeTicket: (id: number) =>
        apiRequest<{ ticket: SupportTicket }>(`/api/v1/support/tickets/${id}/close`, {
            method: 'POST',
        }),

    downloadAttachment: (messageId: number) =>
        apiDownload(`/api/v1/support/attachments/${messageId}`, `ticket-attachment-${messageId}`),
};

export const adminApi = {
    deposits: (status?: string) => apiRequest<Paginator<BankDeposit>>('/api/v1/admin/deposits', { query: { status } }),

    fetchDepositReceiptBlob: (id: number) => apiFetchBlob(`/api/v1/admin/deposits/${id}/receipt`),

    downloadDepositReceipt: (id: number) =>
        apiDownload(`/api/v1/admin/deposits/${id}/receipt`, `admin-deposit-receipt-${id}`),

    approveDeposit: (id: number) =>
        apiRequest<{ deposit: BankDeposit }>(`/api/v1/admin/deposits/${id}/approve`, { method: 'POST' }),

    rejectDeposit: (id: number, reason: string) =>
        apiRequest<{ deposit: BankDeposit }>(`/api/v1/admin/deposits/${id}/reject`, {
            method: 'POST',
            body: { reason },
        }),

    withdrawals: (status?: string) =>
        apiRequest<Paginator<WithdrawalRequest>>('/api/v1/admin/withdrawals', { query: { status } }),

    completeWithdrawal: (id: number, bank_reference: string) =>
        apiRequest<{ withdrawal: WithdrawalRequest }>(`/api/v1/admin/withdrawals/${id}/complete`, {
            method: 'POST',
            body: { bank_reference },
        }),

    rejectWithdrawal: (id: number, reason: string) =>
        apiRequest<{ withdrawal: WithdrawalRequest }>(`/api/v1/admin/withdrawals/${id}/reject`, {
            method: 'POST',
            body: { reason },
        }),

    users: () => apiRequest<Paginator<AdminUserRecord>>('/api/v1/admin/users'),

    freezeUser: (userId: number, reason: string) =>
        apiRequest<{ user: UserSummary }>(`/api/v1/admin/users/${userId}/freeze`, {
            method: 'POST',
            body: { reason },
        }),

    unfreezeUser: (userId: number) =>
        apiRequest<{ user: UserSummary }>(`/api/v1/admin/users/${userId}/unfreeze`, { method: 'POST' }),

    updateUserLimits: (
        userId: number,
        payload: { custom_daily_limit_minor?: number | null; custom_monthly_limit_minor?: number | null },
    ) =>
        apiRequest<{ user: UserSummary }>(`/api/v1/admin/users/${userId}/limits`, {
            method: 'PATCH',
            body: payload,
        }),

    treasurySummary: () => apiRequest<{ treasury: CurrencyTreasurySummary[] }>('/api/v1/admin/treasury/summary'),

    reconcileLedger: () => apiRequest<{ reconciliation: ReconciliationReport }>('/api/v1/admin/ledger/reconcile'),

    currencies: () => apiRequest<{ currencies: Currency[] }>('/api/v1/admin/currencies'),

    createCurrency: (payload: {
        code: string;
        name: string;
        symbol: string;
        minor_unit_digits?: number;
        is_active?: boolean;
    }) =>
        apiRequest<{ currency: Currency }>('/api/v1/admin/currencies', {
            method: 'POST',
            body: payload,
        }),

    updateCurrency: (code: string, payload: { name?: string; symbol?: string; is_active?: boolean }) =>
        apiRequest<{ currency: Currency }>(`/api/v1/admin/currencies/${code}`, {
            method: 'PATCH',
            body: payload,
        }),

    exchangeRates: () => apiRequest<{ exchange_rates: ExchangeRate[] }>('/api/v1/admin/exchange-rates'),

    upsertExchangeRate: (payload: {
        base_currency: string;
        quote_currency: string;
        rate: string;
        spread_bps?: number;
        is_active?: boolean;
        reason?: string;
    }) =>
        apiRequest<{ exchange_rate: ExchangeRate }>('/api/v1/admin/exchange-rates', {
            method: 'PUT',
            body: payload,
        }),

    exchangeRateRevisions: () => apiRequest<Paginator<ExchangeRateRevision>>('/api/v1/admin/exchange-rates/revisions'),

    settings: () => apiRequest<{ settings: WalletSettings }>('/api/v1/admin/settings'),

    updateSettings: (payload: {
        p2p_fee_bps?: number;
        withdrawal_fee_bps?: number;
        withdrawal_fixed_fee_minor?: number;
        daily_limit_usd_minor?: number;
        monthly_limit_usd_minor?: number;
        savings_default_apy_bps?: number;
        admin_interest_share_bps?: number;
        savings_min_balance_usd_minor?: number;
        deposit_bank_accounts?: DepositBankInstruction[];
        reason?: string;
    }) =>
        apiRequest<{ settings: WalletSettings }>('/api/v1/admin/settings', {
            method: 'PATCH',
            body: payload,
        }),

    settingRevisions: () => apiRequest<Paginator<WalletSettingRevision>>('/api/v1/admin/settings/revisions'),

    savingsPlans: () => apiRequest<{ plans: SavingsPlanView[] }>('/api/v1/admin/savings/plans'),

    createSavingsPlan: (payload: {
        slug: string;
        name: string;
        description?: string;
        payout_frequency: 'daily' | 'weekly' | 'monthly';
        annual_interest_rate_bps: number;
        admin_share_bps: number;
        min_balance_usd_minor: number;
        is_active?: boolean;
    }) =>
        apiRequest<{ plan: SavingsPlan }>('/api/v1/admin/savings/plans', {
            method: 'POST',
            body: payload,
        }),

    updateSavingsPlan: (
        id: number,
        payload: {
            name?: string;
            description?: string;
            annual_interest_rate_bps?: number;
            admin_share_bps?: number;
            min_balance_usd_minor?: number;
            is_active?: boolean;
        },
    ) =>
        apiRequest<{ plan: SavingsPlan }>(`/api/v1/admin/savings/plans/${id}`, {
            method: 'PATCH',
            body: payload,
        }),

    upsertSavingsMinimum: (planId: number, currency: string, min_balance_minor: number) =>
        apiRequest<{ minimum: SavingsPlanCurrencyMinimum }>(
            `/api/v1/admin/savings/plans/${planId}/minimums/${currency}`,
            { method: 'PUT', body: { min_balance_minor } },
        ),

    triggerSavingsAccrual: () =>
        apiRequest<{ accrual: SavingsAccrualSummary }>('/api/v1/admin/savings/accrue', { method: 'POST' }),

    supportTickets: (params?: { status?: TicketStatus | ''; priority?: TicketPriority | '' }) =>
        apiRequest<Paginator<SupportTicket>>('/api/v1/admin/support/tickets', {
            query: {
                status: params?.status || undefined,
                priority: params?.priority || undefined,
            },
        }),

    showSupportTicket: (id: number) =>
        apiRequest<{ ticket: SupportTicketDetail }>(`/api/v1/admin/support/tickets/${id}`),

    replySupportTicket: (id: number, payload: FormData | { body: string; is_internal_note?: boolean }) =>
        apiRequest<{ ticket: SupportTicket; message: SupportTicketMessage }>(
            `/api/v1/admin/support/tickets/${id}/messages`,
            { method: 'POST', body: payload },
        ),

    updateSupportTicket: (
        id: number,
        payload: { status?: TicketStatus; priority?: TicketPriority; assigned_to_user_id?: number },
    ) =>
        apiRequest<{ ticket: SupportTicket }>(`/api/v1/admin/support/tickets/${id}`, {
            method: 'PATCH',
            body: payload,
        }),

    downloadSupportAttachment: (messageId: number) =>
        apiDownload(`/api/v1/admin/support/attachments/${messageId}`, `admin-ticket-attachment-${messageId}`),

    permissions: () => apiRequest<{ permissions: Permission[] }>('/api/v1/admin/permissions'),

    roles: () => apiRequest<{ roles: Role[] }>('/api/v1/admin/roles'),

    createRole: (payload: { slug: string; name: string; description?: string; permissions: string[] }) =>
        apiRequest<{ role: Role }>('/api/v1/admin/roles', { method: 'POST', body: payload }),

    updateRole: (roleId: number, payload: { name?: string; description?: string; permissions?: string[] }) =>
        apiRequest<{ role: Role }>(`/api/v1/admin/roles/${roleId}`, { method: 'PATCH', body: payload }),

    deleteRole: (roleId: number) =>
        apiRequest<{ message: string }>(`/api/v1/admin/roles/${roleId}`, { method: 'DELETE' }),

    staff: () => apiRequest<{ staff: UserSummary[] }>('/api/v1/admin/staff'),

    createStaff: (payload: {
        name: string;
        username: string;
        email: string;
        mobile: string;
        password: string;
        role_ids: number[];
    }) =>
        apiRequest<{ staff: UserSummary }>('/api/v1/admin/staff', {
            method: 'POST',
            body: payload,
        }),

    assignStaffRoles: (userId: number, role_ids: number[]) =>
        apiRequest<{ staff: UserSummary }>(`/api/v1/admin/staff/${userId}/roles`, {
            method: 'PUT',
            body: { role_ids },
        }),

    auditLogs: () => apiRequest<Paginator<AuditLog>>('/api/v1/admin/audit-logs'),
};
