export type UserStatus = 'active' | 'frozen' | 'deactivated';

export interface UserSummary {
    id: number;
    name: string;
    username: string;
    email: string;
    mobile: string;
    default_currency: string;
    email_verified: boolean;
    email_verified_at: string | number | null;
    has_pin: boolean;
    status: UserStatus;
    frozen_reason: string | null;
    is_super_admin: boolean;
    locale: string;
    theme: string;
    permissions: string[];
    created_at: string | number;
}

export interface AuthResponse {
    token: string;
    token_type: string;
    user: UserSummary;
}

export interface Currency {
    code: string;
    name: string;
    symbol: string;
    minor_unit_digits: number;
    is_base: boolean;
    is_active: boolean;
    created_at?: string | number;
    updated_at?: string | number;
}

export interface ExchangeRate {
    id: number;
    base_currency: string;
    quote_currency: string;
    rate: string | number;
    spread_bps: number;
    is_active: boolean;
    updated_by_user_id: number | null;
    created_at?: string | number;
    updated_at?: string | number;
}

export interface ExchangeRateRevision {
    id: number;
    exchange_rate_id: number;
    base_currency: string;
    quote_currency: string;
    rate: string | number;
    spread_bps: number;
    changed_by_user_id: number | null;
    reason: string | null;
    created_at: string | number;
}

export interface FxQuote {
    from_currency: string;
    to_currency: string;
    mid_rate: string | number;
    effective_rate: string | number;
    spread_bps: number;
    from_amount_minor: number;
    gross_converted_minor: number;
    to_amount_minor: number;
    spread_minor: number;
}

export interface LimitSnapshot {
    daily_limit_usd_minor: number;
    monthly_limit_usd_minor: number;
    daily_used_usd_minor: number;
    monthly_used_usd_minor: number;
    daily_remaining_usd_minor: number;
    monthly_remaining_usd_minor: number;
}

export interface WalletSummary {
    currency: string;
    main_balance_minor: number;
    withdrawal_hold_minor: number;
    savings_total_minor: number;
    limits: LimitSnapshot;
}

export type LedgerTransactionKind =
    | 'deposit'
    | 'p2p_transfer'
    | 'p2p_cross_currency_transfer'
    | 'withdrawal_hold'
    | 'withdrawal_complete'
    | 'withdrawal_release'
    | 'savings_fund'
    | 'savings_withdraw'
    | 'savings_interest'
    | 'admin_adjustment';

export type AccountType =
    | 'user_main'
    | 'user_savings'
    | 'user_withdrawal_hold'
    | 'system_deposit_clearing'
    | 'system_withdrawal_clearing'
    | 'system_fee_revenue'
    | 'system_interest_pool'
    | 'system_interest_revenue'
    | 'system_fx_clearing'
    | 'system_fx_spread';

export type EntryDirection = 'debit' | 'credit';

export interface StatementEntryRow {
    entry_id: number;
    ledger_transaction_id: number;
    kind: LedgerTransactionKind;
    reference_type: string | null;
    reference_id: number | null;
    description: string | null;
    ledger_account_id: number;
    account_type: AccountType;
    account_name: string | null;
    direction: EntryDirection;
    amount_minor: number;
    currency: string;
    balance_after_minor: number;
    created_at: string | number;
}

export interface LedgerTransaction {
    id: number;
    idempotency_key: string;
    kind: LedgerTransactionKind;
    reference_type: string | null;
    reference_id: number | null;
    description: string | null;
    metadata_json?: unknown;
    created_by_user_id: number | null;
    created_at: string | number;
}

export interface TransactionReceipt {
    transaction: LedgerTransaction;
    entries: StatementEntryRow[];
}

export interface DepositBankInstruction {
    bank_name: string;
    account_name: string;
    account_number: string;
    iban: string;
    currency: string;
}

export type DepositStatus = 'pending' | 'approved' | 'rejected';

export interface BankDeposit {
    id: number;
    user_id: number;
    currency: string;
    amount_minor: number;
    sender_bank_name: string;
    sender_account_name: string;
    transfer_reference: string;
    receipt_disk: string;
    receipt_path: string;
    receipt_mime: string;
    receipt_size_bytes: number;
    receipt_sha256: string;
    status: DepositStatus;
    reviewed_by_user_id: number | null;
    reviewed_at: string | number | null;
    rejection_reason: string | null;
    ledger_transaction_id: number | null;
    created_at: string | number;
    updated_at: string | number;
}

export interface UserBankAccount {
    id: number;
    user_id: number;
    bank_name: string;
    account_holder_name: string;
    account_number: string;
    iban: string | null;
    currency: string;
    is_default: boolean;
    created_at: string | number;
    updated_at: string | number;
}

export interface TransferQuote {
    sender_currency: string;
    recipient_currency: string;
    amount_minor: number;
    fee_minor: number;
    total_debit_minor: number;
    recipient_amount_minor: number;
    base_amount_usd_minor: number;
    fx: FxQuote | null;
    limits: LimitSnapshot;
}

export interface Transfer {
    id: number;
    idempotency_key: string;
    sender_user_id: number;
    recipient_user_id: number;
    sender_currency: string;
    recipient_currency: string;
    amount_minor: number;
    fee_minor: number;
    total_debit_minor: number;
    recipient_amount_minor: number;
    fx_rate_used: string | number | null;
    fx_spread_bps: number;
    fx_spread_minor: number;
    base_amount_usd_minor: number;
    note: string | null;
    status: 'completed';
    ledger_transaction_id: number;
    created_at: string | number;
}

export type WithdrawalStatus = 'pending' | 'completed' | 'rejected' | 'cancelled';

export interface WithdrawalRequest {
    id: number;
    idempotency_key: string;
    user_id: number;
    currency: string;
    amount_minor: number;
    fee_minor: number;
    total_hold_minor: number;
    base_amount_usd_minor: number;
    bank_name: string;
    account_holder_name: string;
    account_number: string;
    iban: string | null;
    status: WithdrawalStatus;
    bank_reference: string | null;
    rejection_reason: string | null;
    reviewed_by_user_id: number | null;
    reviewed_at: string | number | null;
    hold_ledger_transaction_id: number;
    settlement_ledger_transaction_id: number | null;
    release_ledger_transaction_id: number | null;
    created_at: string | number;
    updated_at: string | number;
}

export type PayoutFrequency = 'daily' | 'weekly' | 'monthly';
export type SavingsAccountStatus = 'active' | 'closed';
export type InterestPayoutStatus = 'paid' | 'skipped_below_min' | 'skipped_zero_yield' | 'skipped_account_frozen';

export interface SavingsPlan {
    id: number;
    slug: string;
    name: string;
    description: string | null;
    payout_frequency: PayoutFrequency;
    annual_interest_rate_bps: number;
    admin_share_bps: number;
    min_balance_usd_minor: number;
    is_active: boolean;
    created_at: string | number;
    updated_at: string | number;
}

export interface SavingsPlanCurrencyMinimum {
    id: number;
    savings_plan_id: number;
    currency: string;
    min_balance_minor: number;
    created_at: string | number;
    updated_at: string | number;
}

export interface SavingsPlanView {
    plan: SavingsPlan;
    currency: string;
    effective_min_balance_minor: number;
    currency_minimums: SavingsPlanCurrencyMinimum[];
}

export interface SavingsAccount {
    id: number;
    user_id: number;
    savings_plan_id: number;
    ledger_account_id: number;
    name: string;
    currency: string;
    status: SavingsAccountStatus;
    opened_at: string | number;
    closed_at: string | number | null;
    last_interest_paid_at: string | number | null;
    next_payout_at: string | number;
    total_interest_earned_minor: number;
    total_admin_share_minor: number;
    created_at: string | number;
    updated_at: string | number;
}

export interface SavingsAccountView {
    account: SavingsAccount;
    balance_minor: number;
    effective_min_balance_minor: number;
    plan: SavingsPlan;
}

export interface SavingsInterestPayout {
    id: number;
    savings_account_id: number;
    period_key: string;
    principal_minor: number;
    annual_rate_bps: number;
    admin_share_bps: number;
    gross_interest_minor: number;
    user_net_minor: number;
    admin_share_minor: number;
    currency: string;
    status: InterestPayoutStatus;
    ledger_transaction_id: number | null;
    created_at: string | number;
}

export interface PeerSummary {
    id: number;
    name: string;
    username: string;
    default_currency: string;
}

export interface Friendship {
    id: number;
    user_low_id: number;
    user_high_id: number;
    requester_id: number;
    status: 'pending' | 'accepted' | 'declined' | 'blocked';
    blocked_by_user_id: number | null;
    responded_at: string | number | null;
    created_at: string | number;
    updated_at: string | number;
}

export interface FriendView {
    friendship_id: number;
    conversation_id: number | null;
    peer: PeerSummary;
}

export interface FriendRequestView {
    friendship: Friendship;
    peer: PeerSummary;
}

export interface Conversation {
    id: number;
    user_low_id: number;
    user_high_id: number;
    last_message_at: string | number | null;
    created_at: string | number;
    updated_at: string | number;
}

export interface ConversationView {
    conversation: Conversation;
    peer: PeerSummary;
    unread_count: number;
}

export type MessageKind = 'text' | 'payment_request' | 'payment_completed';

export interface ChatMessage {
    id: number;
    conversation_id: number;
    sender_user_id: number;
    kind: MessageKind;
    body: string;
    payment_request_id: number | null;
    read_at: string | number | null;
    created_at: string | number;
}

export type PaymentRequestStatus = 'pending' | 'paid' | 'declined' | 'cancelled' | 'expired';

export interface PaymentRequest {
    id: number;
    conversation_id: number;
    requester_user_id: number;
    payer_user_id: number;
    currency: string;
    amount_minor: number;
    note: string | null;
    status: PaymentRequestStatus;
    transfer_id: number | null;
    expires_at: string | number | null;
    paid_at: string | number | null;
    responded_at: string | number | null;
    created_at: string | number;
    updated_at: string | number;
}

export interface UserNotification {
    id: number;
    user_id: number;
    kind: string;
    title: string;
    body: string;
    data_json: Record<string, unknown> | null;
    read_at: string | number | null;
    created_at: string | number;
}

export interface Paginator<T> {
    data: T[];
    current_page?: number;
    last_page?: number;
    per_page?: number;
    total?: number;
}

export interface NotificationsResponse {
    unread_count: number;
    notifications: Paginator<UserNotification>;
}

export type TicketCategory = 'deposit' | 'withdrawal' | 'transfer' | 'savings' | 'account' | 'security' | 'other';
export type TicketPriority = 'low' | 'normal' | 'high' | 'urgent';
export type TicketStatus = 'open' | 'in_progress' | 'waiting_on_user' | 'resolved' | 'closed';

export interface SupportTicket {
    id: number;
    ticket_number: string;
    user_id: number;
    assigned_to_user_id: number | null;
    subject: string;
    category: TicketCategory;
    priority: TicketPriority;
    status: TicketStatus;
    closed_at: string | number | null;
    created_at: string | number;
    updated_at: string | number;
}

export interface SupportTicketMessage {
    id: number;
    support_ticket_id: number;
    sender_user_id: number;
    is_staff: boolean;
    is_internal_note: boolean;
    body: string;
    attachment_disk: string | null;
    attachment_path: string | null;
    attachment_mime: string | null;
    attachment_size_bytes: number | null;
    created_at: string | number;
}

export interface SupportTicketDetail {
    ticket: SupportTicket;
    messages: SupportTicketMessage[];
}

export interface CurrencyTreasurySummary {
    currency: string;
    fee_revenue_minor: number;
    interest_revenue_minor: number;
    fx_spread_minor: number;
    fx_clearing_minor: number;
    deposit_clearing_minor: number;
    withdrawal_clearing_minor: number;
    interest_pool_minor: number;
    user_main_liabilities_minor: number;
    user_savings_liabilities_minor: number;
    user_withdrawal_hold_liabilities_minor: number;
}

export interface ReconciliationReport {
    checked_at: string | number;
    accounts_checked: number;
    unbalanced_transactions: Array<{
        ledger_transaction_id: number;
        currency: string;
        total_debits: number;
        total_credits: number;
        entry_count: number;
    }>;
    account_mismatches: Array<{
        account_id: number;
        currency: string;
        stored_balance_minor: number;
        expected_balance_minor: number;
    }>;
    currency_imbalances: Array<{
        currency: string;
        credit_normal_total_minor: number;
        debit_normal_total_minor: number;
    }>;
    is_healthy: boolean;
}

export interface WalletSettings {
    id: number;
    slug: string;
    p2p_fee_bps: number;
    withdrawal_fee_bps: number;
    withdrawal_fixed_fee_minor: number;
    daily_limit_usd_minor: number;
    monthly_limit_usd_minor: number;
    savings_default_apy_bps: number;
    admin_interest_share_bps: number;
    savings_min_balance_usd_minor: number;
    deposit_bank_accounts_json: DepositBankInstruction[];
    updated_by_user_id: number | null;
    created_at: string | number;
    updated_at: string | number;
}

export interface WalletSettingRevision {
    id: number;
    wallet_setting_id: number;
    snapshot_json: WalletSettings;
    changed_by_user_id: number | null;
    reason: string | null;
    created_at: string | number;
}

export interface AdminUserRecord {
    id: number;
    name: string;
    username: string;
    email: string;
    mobile: string;
    default_currency: string;
    email_verified_at: string | number | null;
    is_super_admin: boolean;
    status: UserStatus;
    frozen_at: string | number | null;
    frozen_reason: string | null;
    frozen_by_user_id: number | null;
    deactivated_at: string | number | null;
    custom_daily_limit_minor: number | null;
    custom_monthly_limit_minor: number | null;
    locale: string;
    theme: string;
    created_at: string | number;
    updated_at: string | number;
}

export type SavingsAccrualSummary = Record<string, unknown>;

export interface Permission {
    id: number;
    key: string;
    group_name: string;
    description: string | null;
}

export interface Role {
    id: number;
    slug: string;
    name: string;
    description: string | null;
    is_system: boolean;
    permissions?: Permission[];
}

export interface AuditLog {
    id: number;
    actor_user_id: number | null;
    action: string;
    target_type: string | null;
    target_id: string | null;
    before_json: unknown;
    after_json: unknown;
    ip_address: string | null;
    created_at: string | number;
}
