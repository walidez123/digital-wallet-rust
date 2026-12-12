import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Head, Link } from '@inertiajs/react';
import { AppShell } from '../components/AppShell';
import { Icon } from '../components/Icons';
import { Modal } from '../components/Modal';
import { SnapshotDonut } from '../components/SnapshotDonut';
import { WeeklyChart } from '../components/WeeklyChart';
import { useAuth, usePreferences, useSearch, useToast } from '../context/AppProviders';
import { ApiError, ledgerApi, newIdempotencyKey, savingsApi, socialApi, walletApi } from '../lib/api';
import { formatDate, formatDateTime, formatMinor, getMinorDigits, parseToMinor } from '../lib/format';
import type {
    BankDeposit,
    DepositBankInstruction,
    FriendView,
    FxQuote,
    LedgerTransactionKind,
    SavingsAccountView,
    StatementEntryRow,
    TransactionReceipt,
    TransferQuote,
    UserBankAccount,
    WalletSummary,
    WithdrawalRequest,
} from '../types/wallet';

type QuickAction = 'send' | 'deposit' | 'withdraw' | 'fx';

function statusBadgeClass(status: string): string {
    if (status === 'approved' || status === 'completed') {
        return 'dw-badge dw-badge--success';
    }
    if (status === 'rejected' || status === 'cancelled') {
        return 'dw-badge dw-badge--danger';
    }
    return 'dw-badge dw-badge--warn';
}

export default function Dashboard() {
    const { user, currencies, currenciesMap } = useAuth();
    const { lang, t } = usePreferences();
    const { query } = useSearch();
    const { showToast } = useToast();

    const [summary, setSummary] = useState<WalletSummary | null>(null);
    const [transactions, setTransactions] = useState<StatementEntryRow[]>([]);
    const [bankAccounts, setBankAccounts] = useState<UserBankAccount[]>([]);
    const [deposits, setDeposits] = useState<BankDeposit[]>([]);
    const [withdrawals, setWithdrawals] = useState<WithdrawalRequest[]>([]);
    const [instructions, setInstructions] = useState<DepositBankInstruction[]>([]);
    const [savingsAccounts, setSavingsAccounts] = useState<SavingsAccountView[]>([]);
    const [friends, setFriends] = useState<FriendView[]>([]);
    const [loadingData, setLoadingData] = useState(true);

    const [action, setAction] = useState<QuickAction>('send');
    const [dirFilter, setDirFilter] = useState<'all' | 'in' | 'out'>('all');
    const [kindFilter, setKindFilter] = useState<LedgerTransactionKind | ''>('');
    const [selectedBankId, setSelectedBankId] = useState<number | null>(null);

    // Send transfer form
    const [sendRecipient, setSendRecipient] = useState('');
    const [sendAmount, setSendAmount] = useState('');
    const [sendNote, setSendNote] = useState('');
    const [sendPin, setSendPin] = useState('');
    const [transferQuote, setTransferQuote] = useState<TransferQuote | null>(null);
    const [sendError, setSendError] = useState('');
    const [sendBusy, setSendBusy] = useState(false);

    // Deposit form
    const [depAmount, setDepAmount] = useState('');
    const [depFile, setDepFile] = useState<File | null>(null);
    const depFileInputRef = useRef<HTMLInputElement | null>(null);
    const [depError, setDepError] = useState('');
    const [depBusy, setDepBusy] = useState(false);

    // Withdraw form
    const [wdMode, setWdMode] = useState<'saved' | 'inline'>('saved');
    const [wdAmount, setWdAmount] = useState('');
    const [wdBankName, setWdBankName] = useState('');
    const [wdHolderName, setWdHolderName] = useState('');
    const [wdAccountNumber, setWdAccountNumber] = useState('');
    const [wdIban, setWdIban] = useState('');
    const [wdPin, setWdPin] = useState('');
    const [wdError, setWdError] = useState('');
    const [wdBusy, setWdBusy] = useState(false);

    // FX converter form
    const [fxFrom, setFxFrom] = useState('USD');
    const [fxTo, setFxTo] = useState('EGP');
    const [fxAmount, setFxAmount] = useState('100');
    const [fxQuote, setFxQuote] = useState<FxQuote | null>(null);
    const [fxError, setFxError] = useState('');
    const [fxBusy, setFxBusy] = useState(false);

    // Modals
    const [receiptModal, setReceiptModal] = useState<TransactionReceipt | null>(null);
    const [receiptLoading, setReceiptLoading] = useState(false);
    const [bankModalOpen, setBankModalOpen] = useState(false);
    const [newBankName, setNewBankName] = useState('');
    const [newBankHolder, setNewBankHolder] = useState('');
    const [newBankNumber, setNewBankNumber] = useState('');
    const [newBankIban, setNewBankIban] = useState('');
    const [newBankCurrency, setNewBankCurrency] = useState('');
    const [newBankDefault, setNewBankDefault] = useState(true);
    const [bankModalError, setBankModalError] = useState('');
    const [bankModalBusy, setBankModalBusy] = useState(false);

    const userCurrency = summary?.currency ?? user?.default_currency ?? 'USD';
    const userMinorDigits = getMinorDigits(userCurrency, currenciesMap);
    const isFrozen = user?.status === 'frozen';

    useEffect(() => {
        if (user?.default_currency) {
            setFxFrom(user.default_currency);
            setFxTo(user.default_currency === 'USD' ? 'EGP' : 'USD');
            setNewBankCurrency(user.default_currency);
        }
    }, [user?.default_currency]);

    const loadDashboard = useCallback(async () => {
        if (!user || !user.email_verified) {
            return;
        }
        setLoadingData(true);
        try {
            const [sumRes, txRes, bankRes, depRes, wdRes, instRes, savRes, frRes] = await Promise.all([
                walletApi.summary(),
                walletApi.transactions({ kind: kindFilter, limit: 60 }),
                walletApi.bankAccounts(),
                walletApi.deposits(),
                walletApi.withdrawals(),
                walletApi.depositInstructions(),
                savingsApi.accounts(),
                socialApi.friends().catch(() => ({ friends: [] as FriendView[] })),
            ]);
            setSummary(sumRes.wallet);
            setTransactions(txRes.transactions);
            setBankAccounts(bankRes.bank_accounts);
            setDeposits(depRes.data);
            setWithdrawals(wdRes.data);
            setInstructions(instRes.deposit_bank_accounts);
            setSavingsAccounts(savRes.accounts);
            setFriends(frRes.friends);

            setSelectedBankId((prev) => {
                if (prev && bankRes.bank_accounts.some((b) => b.id === prev)) {
                    return prev;
                }
                const def = bankRes.bank_accounts.find((b) => b.is_default) ?? bankRes.bank_accounts[0];
                return def ? def.id : null;
            });
            if (bankRes.bank_accounts.length === 0) {
                setWdMode('inline');
            }
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        } finally {
            setLoadingData(false);
        }
    }, [user, kindFilter, showToast]);

    useEffect(() => {
        void loadDashboard();
    }, [loadDashboard]);

    const { moneyInMinor, moneyOutMinor } = useMemo(() => {
        let inSum = 0;
        let outSum = 0;
        for (const row of transactions) {
            if (row.account_type !== 'user_main') {
                continue;
            }
            if (row.direction === 'credit') {
                inSum += row.amount_minor;
            } else {
                outSum += row.amount_minor;
            }
        }
        return { moneyInMinor: inSum, moneyOutMinor: outSum };
    }, [transactions]);

    const filteredTransactions = useMemo(() => {
        const q = query.trim().toLowerCase();
        return transactions.filter((row) => {
            if (dirFilter === 'in' && row.direction !== 'credit') {
                return false;
            }
            if (dirFilter === 'out' && row.direction !== 'debit') {
                return false;
            }
            if (q) {
                const hay = [
                    t(`kind.${row.kind}`),
                    row.description ?? '',
                    row.account_name ?? '',
                    row.currency,
                    String(row.ledger_transaction_id),
                ]
                    .join(' ')
                    .toLowerCase();
                if (!hay.includes(q)) {
                    return false;
                }
            }
            return true;
        });
    }, [transactions, dirFilter, query, t]);

    const greetingText = useMemo(() => {
        const hour = new Date().getHours();
        const key = hour < 12 ? 'greet.morning' : hour < 18 ? 'greet.afternoon' : 'greet.evening';
        const firstName = user?.name.split(' ')[0] ?? '';
        return t(key, { name: firstName });
    }, [user?.name, t]);

    const openReceipt = async (ledgerTxId: number) => {
        setReceiptLoading(true);
        try {
            const res = await walletApi.transactionReceipt(ledgerTxId);
            setReceiptModal(res.receipt);
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to load receipt.', 'error');
        } finally {
            setReceiptLoading(false);
        }
    };

    const handleDownloadCsv = async () => {
        try {
            await walletApi.downloadCsvStatement();
            showToast('Statement CSV downloaded.');
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to download statement.', 'error');
        }
    };

    const handleQuoteTransfer = async () => {
        setSendError('');
        const amountMinor = parseToMinor(sendAmount, userMinorDigits);
        if (!sendRecipient.trim()) {
            setSendError('Enter recipient @username or +mobile.');
            return;
        }
        if (!amountMinor) {
            setSendError('Enter a valid transfer amount.');
            return;
        }
        setSendBusy(true);
        try {
            const res = await walletApi.quoteTransfer({
                recipient: sendRecipient.trim(),
                amount_minor: amountMinor,
            });
            setTransferQuote(res.quote);
        } catch (err) {
            setTransferQuote(null);
            setSendError(err instanceof ApiError ? err.message : 'Unable to get quote.');
        } finally {
            setSendBusy(false);
        }
    };

    const handleSendTransfer = async (e: React.FormEvent) => {
        e.preventDefault();
        setSendError('');
        const amountMinor = parseToMinor(sendAmount, userMinorDigits);
        if (!sendRecipient.trim() || !amountMinor || !sendPin.trim()) {
            setSendError('Recipient, amount, and transaction PIN are required.');
            return;
        }
        setSendBusy(true);
        try {
            let activeQuote = transferQuote;
            if (!activeQuote || activeQuote.amount_minor !== amountMinor) {
                const q = await walletApi.quoteTransfer({
                    recipient: sendRecipient.trim(),
                    amount_minor: amountMinor,
                });
                activeQuote = q.quote;
                setTransferQuote(activeQuote);
            }
            await walletApi.executeTransfer({
                recipient: sendRecipient.trim(),
                amount_minor: amountMinor,
                pin: sendPin.trim(),
                idempotency_key: newIdempotencyKey(),
                expected_rate: activeQuote.fx?.effective_rate,
                note: sendNote.trim() || undefined,
            });
            showToast(t('send.success'));
            setSendAmount('');
            setSendNote('');
            setSendPin('');
            setTransferQuote(null);
            await loadDashboard();
        } catch (err) {
            setSendError(err instanceof ApiError ? err.message : 'Transfer failed.');
        } finally {
            setSendBusy(false);
        }
    };

    const handleSubmitDeposit = async (e: React.FormEvent) => {
        e.preventDefault();
        setDepError('');
        const amountMinor = parseToMinor(depAmount, userMinorDigits);
        if (!amountMinor || !depFile) {
            setDepError('Amount and a transaction screenshot or PDF file are required.');
            return;
        }
        const fd = new FormData();
        fd.append('amount_minor', String(amountMinor));
        fd.append('receipt', depFile);

        setDepBusy(true);
        try {
            await walletApi.submitDeposit(fd);
            showToast(t('deposit.success'));
            setDepAmount('');
            setDepFile(null);
            if (depFileInputRef.current) {
                depFileInputRef.current.value = '';
            }
            await loadDashboard();
        } catch (err) {
            setDepError(err instanceof ApiError ? err.message : 'Deposit submission failed.');
        } finally {
            setDepBusy(false);
        }
    };

    const handleRequestWithdrawal = async (e: React.FormEvent) => {
        e.preventDefault();
        setWdError('');
        const amountMinor = parseToMinor(wdAmount, userMinorDigits);
        if (!amountMinor || !wdPin.trim()) {
            setWdError('Amount and transaction PIN are required.');
            return;
        }
        if (wdMode === 'saved' && !selectedBankId) {
            setWdError('Please select a saved bank account or enter bank details.');
            return;
        }
        if (wdMode === 'inline' && (!wdBankName.trim() || !wdHolderName.trim() || !wdAccountNumber.trim())) {
            setWdError('Bank name, account holder name, and account number are required.');
            return;
        }

        setWdBusy(true);
        try {
            await walletApi.requestWithdrawal({
                amount_minor: amountMinor,
                bank_account_id: wdMode === 'saved' ? (selectedBankId ?? undefined) : undefined,
                bank_name: wdMode === 'inline' ? wdBankName.trim() : undefined,
                account_holder_name: wdMode === 'inline' ? wdHolderName.trim() : undefined,
                account_number: wdMode === 'inline' ? wdAccountNumber.trim() : undefined,
                iban: wdMode === 'inline' && wdIban.trim() ? wdIban.trim() : undefined,
                pin: wdPin.trim(),
                idempotency_key: newIdempotencyKey(),
            });
            showToast(t('withdraw.success'));
            setWdAmount('');
            setWdPin('');
            await loadDashboard();
        } catch (err) {
            setWdError(err instanceof ApiError ? err.message : 'Withdrawal failed.');
        } finally {
            setWdBusy(false);
        }
    };

    const handleCancelWithdrawal = async (id: number) => {
        try {
            await walletApi.cancelWithdrawal(id);
            showToast(t('withdraw.cancelled'));
            await loadDashboard();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to cancel withdrawal.', 'error');
        }
    };

    const handleQuoteFx = async (e: React.FormEvent) => {
        e.preventDefault();
        setFxError('');
        const digits = getMinorDigits(fxFrom, currenciesMap);
        const amountMinor = parseToMinor(fxAmount, digits);
        if (!amountMinor) {
            setFxError('Enter a valid amount to convert.');
            return;
        }
        setFxBusy(true);
        try {
            const res = await ledgerApi.quoteFx(fxFrom, fxTo, amountMinor);
            setFxQuote(res.quote);
        } catch (err) {
            setFxQuote(null);
            setFxError(err instanceof ApiError ? err.message : 'Unable to quote FX.');
        } finally {
            setFxBusy(false);
        }
    };

    const handleAddBankAccount = async (e: React.FormEvent) => {
        e.preventDefault();
        setBankModalError('');
        if (!newBankName.trim() || !newBankHolder.trim() || !newBankNumber.trim()) {
            setBankModalError('Bank name, account holder, and account number are required.');
            return;
        }
        setBankModalBusy(true);
        try {
            await walletApi.createBankAccount({
                bank_name: newBankName.trim(),
                account_holder_name: newBankHolder.trim(),
                account_number: newBankNumber.trim(),
                iban: newBankIban.trim() || undefined,
                currency: newBankCurrency || userCurrency,
                is_default: newBankDefault,
            });
            showToast(t('banks.added'));
            setBankModalOpen(false);
            setNewBankName('');
            setNewBankHolder('');
            setNewBankNumber('');
            setNewBankIban('');
            await loadDashboard();
        } catch (err) {
            setBankModalError(err instanceof ApiError ? err.message : 'Unable to add bank account.');
        } finally {
            setBankModalBusy(false);
        }
    };

    const handleDeleteBank = async (id: number) => {
        try {
            await walletApi.deleteBankAccount(id);
            showToast(t('banks.deleted'));
            await loadDashboard();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to delete bank account.', 'error');
        }
    };

    const mainMinor = summary?.main_balance_minor ?? 0;
    const savingsMinor = summary?.savings_total_minor ?? 0;
    const holdMinor = summary?.withdrawal_hold_minor ?? 0;
    const totalAssetsMinor = mainMinor + savingsMinor + holdMinor;
    const netRecentMinor = moneyInMinor - moneyOutMinor;
    const topVault = savingsAccounts.find((v) => v.account.status === 'active') ?? savingsAccounts[0];
    const vaultPct =
        topVault && topVault.effective_min_balance_minor > 0
            ? Math.min(100, Math.round((topVault.balance_minor / topVault.effective_min_balance_minor) * 100))
            : 100;

    return (
        <AppShell>
            <Head title={`${t('nav.overview')} — ${t('brand')}`} />

            <header className="topbar">
                <div className="topbar-text">
                    <h1>{greetingText}</h1>
                    <p className="sub">{t('greet.sub')}</p>
                </div>
                <div className="topbar-actions">
                    <button
                        type="button"
                        className="btn-ghost btn-sm"
                        disabled={loadingData}
                        onClick={() => void loadDashboard()}
                    >
                        <Icon name="refresh" />
                        <span>{t('common.refresh')}</span>
                    </button>
                </div>
            </header>

            {/* Snapshot Row */}
            <div className="snapshot-row">
                <section className="panel" aria-labelledby="snapTitle">
                    <div className="panel-head">
                        <h2 id="snapTitle">{t('snap.title')}</h2>
                    </div>
                    <SnapshotDonut
                        walletMinor={mainMinor}
                        savingsMinor={savingsMinor}
                        holdMinor={holdMinor}
                        currency={userCurrency}
                    />
                </section>

                <section className="panel" aria-labelledby="sumTitle">
                    <div className="panel-head">
                        <h2 id="sumTitle">{t('sum.title')}</h2>
                    </div>
                    <div className="sum-head">
                        <span>{t('sum.colItem')}</span>
                        <span>{t('sum.colValue')}</span>
                    </div>
                    <div className="sum-row">
                        <span className="lab">{t('sum.in')}</span>
                        <span className="val pos">{formatMinor(moneyInMinor, userCurrency, lang, currenciesMap)}</span>
                    </div>
                    <div className="sum-row">
                        <span className="lab">{t('sum.out')}</span>
                        <span className="val">{formatMinor(moneyOutMinor, userCurrency, lang, currenciesMap)}</span>
                    </div>
                    <div className="sum-row">
                        <span className="lab">{t('sum.net')}</span>
                        <span className={`val ${netRecentMinor >= 0 ? 'pos' : 'neg'}`}>
                            {formatMinor(netRecentMinor, userCurrency, lang, currenciesMap, true)}
                        </span>
                    </div>
                    {summary && (
                        <>
                            <div className="sum-row">
                                <span className="lab">{t('sum.dailyLimit')}</span>
                                <span className="val">
                                    {formatMinor(summary.limits.daily_remaining_usd_minor, 'USD', lang, currenciesMap)}
                                </span>
                            </div>
                            <div className="sum-row">
                                <span className="lab">{t('sum.monthlyLimit')}</span>
                                <span className="val">
                                    {formatMinor(
                                        summary.limits.monthly_remaining_usd_minor,
                                        'USD',
                                        lang,
                                        currenciesMap,
                                    )}
                                </span>
                            </div>
                        </>
                    )}
                </section>

                <section className="panel" aria-labelledby="cashTitle">
                    <div className="panel-head">
                        <h2 id="cashTitle">{t('cash.title')}</h2>
                    </div>
                    <div className="sum-head">
                        <span>{t('cash.colLabel')}</span>
                        <span>{t('cash.colAmount')}</span>
                    </div>
                    <div className="sum-row">
                        <span className="lab">{t('cash.main')}</span>
                        <span className="val">{formatMinor(mainMinor, userCurrency, lang, currenciesMap)}</span>
                    </div>
                    <div className="sum-row">
                        <span className="lab">{t('cash.savings')}</span>
                        <span className="val">{formatMinor(savingsMinor, userCurrency, lang, currenciesMap)}</span>
                    </div>
                    <div className="sum-row">
                        <span className="lab">{t('cash.hold')}</span>
                        <span className="val">{formatMinor(holdMinor, userCurrency, lang, currenciesMap)}</span>
                    </div>
                    <div className="sum-row">
                        <span className="lab">{t('cash.total')}</span>
                        <span className="val">{formatMinor(totalAssetsMinor, userCurrency, lang, currenciesMap)}</span>
                    </div>
                    <button
                        type="button"
                        className="btn-ghost btn-sm"
                        style={{ marginTop: 10, width: '100%' }}
                        onClick={() => void handleDownloadCsv()}
                    >
                        <Icon name="download" />
                        <span>{t('cash.exportCsv')}</span>
                    </button>
                </section>
            </div>

            {/* Hero Row: Wallet Card + Quick Actions */}
            <div className="hero-row">
                <section className="wallet-card" aria-label={t('card.brand')}>
                    <div className="wc-top">
                        <span className="wc-brand">
                            <Icon name="wallet" />
                            <span>{t('card.brand')}</span>
                        </span>
                        <span className="wc-type">{userCurrency}</span>
                    </div>
                    <div className="wc-chip" aria-hidden="true">
                        <svg viewBox="0 0 46 34">
                            <rect
                                x="1.5"
                                y="1.5"
                                width="43"
                                height="31"
                                rx="7"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="2"
                                opacity=".85"
                            />
                            <path
                                d="M1.5 12h13M1.5 22h13M31.5 12h13M31.5 22h13M14.5 12v10M31.5 12v10"
                                stroke="currentColor"
                                strokeWidth="1.6"
                                fill="none"
                                opacity=".85"
                            />
                        </svg>
                        <svg viewBox="0 0 24 24" style={{ width: 26, height: 26 }}>
                            <path
                                d="M8 7a5 5 0 0 1 0 10M12 4.5a9 9 0 0 1 0 15M16 2a13 13 0 0 1 0 20"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="1.8"
                                strokeLinecap="round"
                                opacity=".85"
                            />
                        </svg>
                    </div>
                    <div>
                        <span className="wc-balance-label">{t('balance.label')}</span>
                        <div className="wc-balance">{formatMinor(mainMinor, userCurrency, lang, currenciesMap)}</div>
                    </div>
                    <div className="wc-bottom">
                        <div>
                            <small>{t('card.holder')}</small>
                            <span style={{ textTransform: 'uppercase' }}>{user?.name}</span>
                        </div>
                        <div>
                            <small>{t('card.handle')}</small>
                            <span className="wc-number" dir="ltr">
                                @{user?.username}
                            </span>
                        </div>
                    </div>
                </section>

                <section className="panel quick-panel" aria-labelledby="qaTitle">
                    <div className="panel-head">
                        <h2 id="qaTitle">{t('quick.title')}</h2>
                    </div>
                    <div className="quick-grid">
                        {(
                            [
                                { id: 'send', label: t('qa.send'), icon: 'send' },
                                { id: 'deposit', label: t('qa.deposit'), icon: 'plus' },
                                { id: 'withdraw', label: t('qa.withdraw'), icon: 'receive' },
                                { id: 'fx', label: t('qa.fx'), icon: 'fx' },
                            ] as const
                        ).map((item) => (
                            <button
                                key={item.id}
                                type="button"
                                className={`qa-btn${action === item.id ? ' active' : ''}`}
                                aria-pressed={action === item.id}
                                onClick={() => setAction(item.id)}
                            >
                                <Icon name={item.icon} />
                                <span>{item.label}</span>
                            </button>
                        ))}
                    </div>
                    <div className="mini-stats">
                        <div className="mini-stat">
                            <small>{t('sum.in')}</small>
                            <strong className="in">
                                {formatMinor(moneyInMinor, userCurrency, lang, currenciesMap)}
                            </strong>
                        </div>
                        <div className="mini-stat">
                            <small>{t('sum.out')}</small>
                            <strong className="out">
                                {formatMinor(moneyOutMinor, userCurrency, lang, currenciesMap)}
                            </strong>
                        </div>
                    </div>
                </section>
            </div>

            {/* 2-Column Body */}
            <div className="layout">
                <div className="col">
                    <WeeklyChart transactions={transactions} currency={userCurrency} />

                    <section className="panel" id="activity" aria-labelledby="txTitle">
                        <div className="panel-head">
                            <h2 id="txTitle">{t('tx.title')}</h2>
                            <span className="hint" aria-live="polite">
                                {t('tx.count', { n: filteredTransactions.length })}
                            </span>
                        </div>

                        <div className="filters" style={{ marginBottom: 12 }}>
                            {(['all', 'in', 'out'] as const).map((f) => (
                                <button
                                    key={f}
                                    type="button"
                                    className="filter-btn"
                                    aria-pressed={dirFilter === f}
                                    onClick={() => setDirFilter(f)}
                                >
                                    {t(`filter.${f}`)}
                                </button>
                            ))}
                            <select
                                aria-label="Filter by transaction kind"
                                value={kindFilter}
                                onChange={(e) => setKindFilter(e.target.value as LedgerTransactionKind | '')}
                                style={{
                                    marginInlineStart: 'auto',
                                    padding: '7px 12px',
                                    borderRadius: 'var(--btn-radius)',
                                    border: '1px solid var(--line)',
                                    background: 'var(--surface-2)',
                                    fontSize: '0.84rem',
                                }}
                            >
                                <option value="">{t('common.all')}</option>
                                {(
                                    [
                                        'deposit',
                                        'p2p_transfer',
                                        'p2p_cross_currency_transfer',
                                        'withdrawal_hold',
                                        'withdrawal_complete',
                                        'withdrawal_release',
                                        'savings_fund',
                                        'savings_withdraw',
                                        'savings_interest',
                                        'admin_adjustment',
                                    ] as const
                                ).map((k) => (
                                    <option key={k} value={k}>
                                        {t(`kind.${k}`)}
                                    </option>
                                ))}
                            </select>
                        </div>

                        <div className="tx-head" aria-hidden="true">
                            <span />
                            <span>{t('tx.colItem')}</span>
                            <span className="right">{t('cash.colAmount')}</span>
                        </div>

                        {filteredTransactions.length === 0 ? (
                            <p className="tx-empty">{t('tx.empty')}</p>
                        ) : (
                            <ul className="tx-list">
                                {filteredTransactions.map((row) => {
                                    const incoming = row.direction === 'credit';
                                    const signedAmount = incoming ? row.amount_minor : -row.amount_minor;
                                    return (
                                        <li key={row.entry_id}>
                                            <button
                                                type="button"
                                                className="tx tx-btn"
                                                onClick={() => void openReceipt(row.ledger_transaction_id)}
                                                disabled={receiptLoading}
                                            >
                                                <span className={`tx-ic ${incoming ? 'in' : 'out'}`} aria-hidden="true">
                                                    <Icon name={incoming ? 'receive' : 'send'} />
                                                </span>
                                                <span className="tx-main">
                                                    <span className="tx-title">
                                                        {row.description || t(`kind.${row.kind}`)}
                                                    </span>
                                                    <span className="tx-sub">
                                                        {formatDate(row.created_at, lang)} · {t(`kind.${row.kind}`)} ·{' '}
                                                        {row.account_name ?? row.account_type}
                                                    </span>
                                                </span>
                                                <span className={`tx-amount ${incoming ? 'in' : 'out'}`}>
                                                    {formatMinor(signedAmount, row.currency, lang, currenciesMap, true)}
                                                </span>
                                            </button>
                                        </li>
                                    );
                                })}
                            </ul>
                        )}
                    </section>
                </div>

                {/* Right Column */}
                <div className="col">
                    {/* Action Form Panel */}
                    <section className="panel" aria-labelledby="actionTitle">
                        <div className="panel-head">
                            <h2 id="actionTitle">{t(`action.${action}`)}</h2>
                        </div>

                        {action === 'send' && (
                            <form onSubmit={(e) => void handleSendTransfer(e)} noValidate>
                                {sendError && (
                                    <p className="form-error" role="alert">
                                        {sendError}
                                    </p>
                                )}
                                <div className="field">
                                    <label htmlFor="sendRecipient">{t('send.recipient')}</label>
                                    <input
                                        id="sendRecipient"
                                        type="text"
                                        placeholder={t('send.recipientPh')}
                                        value={sendRecipient}
                                        onChange={(e) => {
                                            setSendRecipient(e.target.value);
                                            setTransferQuote(null);
                                        }}
                                    />
                                    {friends.length > 0 && (
                                        <div className="dw-chips">
                                            {friends.slice(0, 5).map((f) => (
                                                <button
                                                    key={f.friendship_id}
                                                    type="button"
                                                    className="dw-chip"
                                                    onClick={() => {
                                                        setSendRecipient(`@${f.peer.username}`);
                                                        setTransferQuote(null);
                                                    }}
                                                >
                                                    @{f.peer.username}
                                                </button>
                                            ))}
                                        </div>
                                    )}
                                </div>
                                <div className="field">
                                    <label htmlFor="sendAmount">{t('common.amount')}</label>
                                    <div className="amount-wrap">
                                        <input
                                            id="sendAmount"
                                            type="text"
                                            inputMode="decimal"
                                            placeholder="0.00"
                                            value={sendAmount}
                                            onChange={(e) => {
                                                setSendAmount(e.target.value);
                                                setTransferQuote(null);
                                            }}
                                        />
                                        <span className="cur">{userCurrency}</span>
                                    </div>
                                </div>

                                {transferQuote && (
                                    <div className="quote-box">
                                        <div className="sum-row" style={{ padding: '4px 0', borderTop: 0 }}>
                                            <span className="lab">{t('send.fee')}</span>
                                            <span className="val">
                                                {formatMinor(
                                                    transferQuote.fee_minor,
                                                    transferQuote.sender_currency,
                                                    lang,
                                                    currenciesMap,
                                                )}
                                            </span>
                                        </div>
                                        <div className="sum-row" style={{ padding: '4px 0' }}>
                                            <span className="lab">{t('send.totalDebit')}</span>
                                            <span className="val">
                                                {formatMinor(
                                                    transferQuote.total_debit_minor,
                                                    transferQuote.sender_currency,
                                                    lang,
                                                    currenciesMap,
                                                )}
                                            </span>
                                        </div>
                                        <div className="sum-row" style={{ padding: '4px 0' }}>
                                            <span className="lab">{t('send.recipientGets')}</span>
                                            <span className="val pos">
                                                {formatMinor(
                                                    transferQuote.recipient_amount_minor,
                                                    transferQuote.recipient_currency,
                                                    lang,
                                                    currenciesMap,
                                                )}
                                            </span>
                                        </div>
                                        {transferQuote.fx && (
                                            <div className="sum-row" style={{ padding: '4px 0' }}>
                                                <span className="lab">{t('send.fxRate')}</span>
                                                <span className="val" dir="ltr">
                                                    1 {transferQuote.fx.from_currency} ={' '}
                                                    {transferQuote.fx.effective_rate} {transferQuote.fx.to_currency}
                                                </span>
                                            </div>
                                        )}
                                    </div>
                                )}

                                <div className="field">
                                    <label htmlFor="sendNote">
                                        {t('common.note')} ({t('common.optional')})
                                    </label>
                                    <input
                                        id="sendNote"
                                        type="text"
                                        placeholder={t('send.notePh')}
                                        value={sendNote}
                                        onChange={(e) => setSendNote(e.target.value)}
                                    />
                                </div>
                                <div className="field">
                                    <label htmlFor="sendPin">{t('common.pin')}</label>
                                    <input
                                        id="sendPin"
                                        type="password"
                                        inputMode="numeric"
                                        maxLength={6}
                                        placeholder={t('common.pinPh')}
                                        value={sendPin}
                                        onChange={(e) => setSendPin(e.target.value)}
                                    />
                                </div>
                                <div className="btn-row">
                                    <button
                                        type="button"
                                        className="btn-ghost"
                                        disabled={sendBusy || isFrozen}
                                        onClick={() => void handleQuoteTransfer()}
                                    >
                                        {t('send.quoteBtn')}
                                    </button>
                                    <button
                                        type="submit"
                                        className="btn-primary"
                                        style={{ flex: 1 }}
                                        disabled={sendBusy || isFrozen}
                                    >
                                        {sendBusy ? (
                                            <span className="spinner" aria-hidden="true" />
                                        ) : (
                                            <Icon name="send" />
                                        )}
                                        <span>{t('send.submit')}</span>
                                    </button>
                                </div>
                            </form>
                        )}

                        {action === 'deposit' && (
                            <>
                                {instructions.length > 0 && (
                                    <div className="quote-box">
                                        <strong style={{ display: 'block', marginBottom: 6 }}>
                                            {t('deposit.instructions')}
                                        </strong>
                                        {instructions.map((inst, idx) => (
                                            <div
                                                key={`${inst.account_number}-${idx}`}
                                                style={{
                                                    paddingTop: idx > 0 ? 8 : 0,
                                                    marginTop: idx > 0 ? 8 : 0,
                                                    borderTop: idx > 0 ? '1px solid var(--line)' : undefined,
                                                    fontSize: '0.82rem',
                                                }}
                                            >
                                                <div>
                                                    <strong>{inst.bank_name}</strong> ({inst.currency})
                                                </div>
                                                <div style={{ color: 'var(--muted)' }}>
                                                    {inst.account_name} · #{inst.account_number}
                                                </div>
                                                <div style={{ color: 'var(--muted)' }} dir="ltr">
                                                    IBAN: {inst.iban}
                                                </div>
                                            </div>
                                        ))}
                                    </div>
                                )}

                                <form onSubmit={(e) => void handleSubmitDeposit(e)} noValidate>
                                    {depError && (
                                        <p className="form-error" role="alert">
                                            {depError}
                                        </p>
                                    )}
                                    <div className="field">
                                        <label htmlFor="depAmount">{t('common.amount')}</label>
                                        <div className="amount-wrap">
                                            <input
                                                id="depAmount"
                                                type="text"
                                                inputMode="decimal"
                                                placeholder="0.00"
                                                value={depAmount}
                                                onChange={(e) => setDepAmount(e.target.value)}
                                            />
                                            <span className="cur">{userCurrency}</span>
                                        </div>
                                    </div>
                                    <div className="field">
                                        <label htmlFor="depReceipt">{t('deposit.receiptFile')}</label>
                                        <input
                                            ref={depFileInputRef}
                                            id="depReceipt"
                                            type="file"
                                            accept=".png,.jpg,.jpeg,.webp,.pdf"
                                            onChange={(e) => setDepFile(e.target.files?.[0] ?? null)}
                                        />
                                    </div>
                                    <button type="submit" className="btn-primary" disabled={depBusy || isFrozen}>
                                        {depBusy ? (
                                            <span className="spinner" aria-hidden="true" />
                                        ) : (
                                            <Icon name="plus" />
                                        )}
                                        <span>{t('deposit.submit')}</span>
                                    </button>
                                </form>

                                {deposits.length > 0 && (
                                    <div style={{ marginTop: 18 }}>
                                        <strong style={{ display: 'block', fontSize: '0.88rem', marginBottom: 8 }}>
                                            {t('deposit.recent')}
                                        </strong>
                                        {deposits.slice(0, 4).map((d) => (
                                            <div className="sum-row" key={d.id}>
                                                <div>
                                                    <div style={{ fontWeight: 700, fontSize: '0.86rem' }}>
                                                        {formatMinor(d.amount_minor, d.currency, lang, currenciesMap)}
                                                    </div>
                                                    <div style={{ fontSize: '0.75rem', color: 'var(--muted)' }}>
                                                        {d.transfer_reference} · {formatDate(d.created_at, lang)}
                                                    </div>
                                                </div>
                                                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                                                    <span className={statusBadgeClass(d.status)}>{d.status}</span>
                                                    <button
                                                        type="button"
                                                        className="btn-ghost btn-sm"
                                                        aria-label="Download receipt"
                                                        onClick={() => void walletApi.downloadDepositReceipt(d.id)}
                                                    >
                                                        <Icon name="download" />
                                                    </button>
                                                </div>
                                            </div>
                                        ))}
                                    </div>
                                )}
                            </>
                        )}

                        {action === 'withdraw' && (
                            <>
                                <div className="dw-seg" style={{ marginBottom: 14 }}>
                                    <button
                                        type="button"
                                        aria-pressed={wdMode === 'saved'}
                                        disabled={bankAccounts.length === 0}
                                        onClick={() => setWdMode('saved')}
                                    >
                                        {t('withdraw.useSaved')}
                                    </button>
                                    <button
                                        type="button"
                                        aria-pressed={wdMode === 'inline'}
                                        onClick={() => setWdMode('inline')}
                                    >
                                        {t('withdraw.useInline')}
                                    </button>
                                </div>

                                <form onSubmit={(e) => void handleRequestWithdrawal(e)} noValidate>
                                    {wdError && (
                                        <p className="form-error" role="alert">
                                            {wdError}
                                        </p>
                                    )}
                                    <div className="field">
                                        <label htmlFor="wdAmount">{t('common.amount')}</label>
                                        <div className="amount-wrap">
                                            <input
                                                id="wdAmount"
                                                type="text"
                                                inputMode="decimal"
                                                placeholder="0.00"
                                                value={wdAmount}
                                                onChange={(e) => setWdAmount(e.target.value)}
                                            />
                                            <span className="cur">{userCurrency}</span>
                                        </div>
                                    </div>

                                    {wdMode === 'saved' ? (
                                        <div className="field">
                                            <label htmlFor="wdBankSelect">{t('withdraw.source')}</label>
                                            <select
                                                id="wdBankSelect"
                                                value={selectedBankId ?? ''}
                                                onChange={(e) => setSelectedBankId(Number(e.target.value))}
                                            >
                                                {bankAccounts.map((b) => (
                                                    <option key={b.id} value={b.id}>
                                                        {b.bank_name} — {b.account_number} ({b.currency})
                                                    </option>
                                                ))}
                                            </select>
                                        </div>
                                    ) : (
                                        <>
                                            <div className="field">
                                                <label htmlFor="wdBankName">{t('withdraw.bankName')}</label>
                                                <input
                                                    id="wdBankName"
                                                    type="text"
                                                    value={wdBankName}
                                                    onChange={(e) => setWdBankName(e.target.value)}
                                                />
                                            </div>
                                            <div className="field">
                                                <label htmlFor="wdHolder">{t('withdraw.holderName')}</label>
                                                <input
                                                    id="wdHolder"
                                                    type="text"
                                                    value={wdHolderName}
                                                    onChange={(e) => setWdHolderName(e.target.value)}
                                                />
                                            </div>
                                            <div className="field">
                                                <label htmlFor="wdAcct">{t('withdraw.accountNumber')}</label>
                                                <input
                                                    id="wdAcct"
                                                    type="text"
                                                    value={wdAccountNumber}
                                                    onChange={(e) => setWdAccountNumber(e.target.value)}
                                                />
                                            </div>
                                            <div className="field">
                                                <label htmlFor="wdIban">{t('withdraw.iban')}</label>
                                                <input
                                                    id="wdIban"
                                                    type="text"
                                                    value={wdIban}
                                                    onChange={(e) => setWdIban(e.target.value)}
                                                />
                                            </div>
                                        </>
                                    )}

                                    <div className="field">
                                        <label htmlFor="wdPin">{t('common.pin')}</label>
                                        <input
                                            id="wdPin"
                                            type="password"
                                            inputMode="numeric"
                                            maxLength={6}
                                            placeholder={t('common.pinPh')}
                                            value={wdPin}
                                            onChange={(e) => setWdPin(e.target.value)}
                                        />
                                    </div>
                                    <button type="submit" className="btn-primary" disabled={wdBusy || isFrozen}>
                                        {wdBusy ? (
                                            <span className="spinner" aria-hidden="true" />
                                        ) : (
                                            <Icon name="receive" />
                                        )}
                                        <span>{t('withdraw.submit')}</span>
                                    </button>
                                </form>

                                {withdrawals.length > 0 && (
                                    <div style={{ marginTop: 18 }}>
                                        <strong style={{ display: 'block', fontSize: '0.88rem', marginBottom: 8 }}>
                                            {t('withdraw.recent')}
                                        </strong>
                                        {withdrawals.slice(0, 4).map((w) => (
                                            <div className="sum-row" key={w.id}>
                                                <div>
                                                    <div style={{ fontWeight: 700, fontSize: '0.86rem' }}>
                                                        {formatMinor(w.amount_minor, w.currency, lang, currenciesMap)}
                                                    </div>
                                                    <div style={{ fontSize: '0.75rem', color: 'var(--muted)' }}>
                                                        {w.bank_name} · {formatDate(w.created_at, lang)}
                                                    </div>
                                                </div>
                                                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                                                    <span className={statusBadgeClass(w.status)}>{w.status}</span>
                                                    {w.status === 'pending' && (
                                                        <button
                                                            type="button"
                                                            className="btn-ghost btn-sm"
                                                            onClick={() => void handleCancelWithdrawal(w.id)}
                                                        >
                                                            {t('withdraw.cancelBtn')}
                                                        </button>
                                                    )}
                                                </div>
                                            </div>
                                        ))}
                                    </div>
                                )}
                            </>
                        )}

                        {action === 'fx' && (
                            <form onSubmit={(e) => void handleQuoteFx(e)} noValidate>
                                {fxError && (
                                    <p className="form-error" role="alert">
                                        {fxError}
                                    </p>
                                )}
                                <div className="form-grid2">
                                    <div className="field">
                                        <label htmlFor="fxFrom">{t('fx.from')}</label>
                                        <select
                                            id="fxFrom"
                                            value={fxFrom}
                                            onChange={(e) => {
                                                setFxFrom(e.target.value);
                                                setFxQuote(null);
                                            }}
                                        >
                                            {currencies.map((c) => (
                                                <option key={c.code} value={c.code}>
                                                    {c.code}
                                                </option>
                                            ))}
                                        </select>
                                    </div>
                                    <div className="field">
                                        <label htmlFor="fxTo">{t('fx.to')}</label>
                                        <select
                                            id="fxTo"
                                            value={fxTo}
                                            onChange={(e) => {
                                                setFxTo(e.target.value);
                                                setFxQuote(null);
                                            }}
                                        >
                                            {currencies.map((c) => (
                                                <option key={c.code} value={c.code}>
                                                    {c.code}
                                                </option>
                                            ))}
                                        </select>
                                    </div>
                                </div>
                                <div className="field">
                                    <label htmlFor="fxAmt">{t('common.amount')}</label>
                                    <div className="amount-wrap">
                                        <input
                                            id="fxAmt"
                                            type="text"
                                            inputMode="decimal"
                                            value={fxAmount}
                                            onChange={(e) => setFxAmount(e.target.value)}
                                        />
                                        <span className="cur">{fxFrom}</span>
                                    </div>
                                </div>
                                {fxQuote && (
                                    <div className="quote-box">
                                        <div className="sum-row" style={{ padding: '4px 0', borderTop: 0 }}>
                                            <span className="lab">{t('fx.midRate')}</span>
                                            <span className="val" dir="ltr">
                                                {fxQuote.mid_rate}
                                            </span>
                                        </div>
                                        <div className="sum-row" style={{ padding: '4px 0' }}>
                                            <span className="lab">{t('fx.effectiveRate')}</span>
                                            <span className="val" dir="ltr">
                                                {fxQuote.effective_rate}
                                            </span>
                                        </div>
                                        <div className="sum-row" style={{ padding: '4px 0' }}>
                                            <span className="lab">{t('fx.converted')}</span>
                                            <span className="val pos">
                                                {formatMinor(
                                                    fxQuote.to_amount_minor,
                                                    fxQuote.to_currency,
                                                    lang,
                                                    currenciesMap,
                                                )}
                                            </span>
                                        </div>
                                    </div>
                                )}
                                <button type="submit" className="btn-primary" disabled={fxBusy}>
                                    {fxBusy ? <span className="spinner" aria-hidden="true" /> : <Icon name="fx" />}
                                    <span>{t('fx.quoteBtn')}</span>
                                </button>
                            </form>
                        )}
                    </section>

                    {/* Saved Bank Accounts */}
                    <section className="panel" aria-labelledby="banksTitle">
                        <div className="panel-head">
                            <h2 id="banksTitle">{t('banks.title')}</h2>
                            <button
                                type="button"
                                className="btn-ghost btn-sm"
                                style={{ marginInlineStart: 'auto' }}
                                disabled={isFrozen}
                                onClick={() => setBankModalOpen(true)}
                            >
                                <Icon name="plus" />
                                <span>{t('banks.add')}</span>
                            </button>
                        </div>
                        {bankAccounts.length === 0 ? (
                            <p style={{ color: 'var(--muted)', fontSize: '0.88rem' }}>{t('banks.empty')}</p>
                        ) : (
                            bankAccounts.map((b, idx) => (
                                <div
                                    key={b.id}
                                    className={`mini-card${idx % 2 === 1 ? ' alt' : ''}`}
                                    aria-pressed={selectedBankId === b.id}
                                    onClick={() => setSelectedBankId(b.id)}
                                    role="button"
                                    tabIndex={0}
                                    onKeyDown={(e) => {
                                        if (e.key === 'Enter' || e.key === ' ') {
                                            e.preventDefault();
                                            setSelectedBankId(b.id);
                                        }
                                    }}
                                >
                                    <span className="mini-card-visual" aria-hidden="true">
                                        <Icon name="card" />
                                    </span>
                                    <span>
                                        <strong>
                                            {b.bank_name}
                                            {b.is_default ? ` · ${t('banks.default')}` : ''}
                                        </strong>
                                        <small dir="ltr">
                                            •••• {b.account_number.slice(-4)} · {b.currency}
                                        </small>
                                    </span>
                                    <button
                                        type="button"
                                        className="icon-btn"
                                        style={{ marginInlineStart: 'auto', width: 34, height: 34 }}
                                        aria-label="Delete bank account"
                                        onClick={(e) => {
                                            e.stopPropagation();
                                            void handleDeleteBank(b.id);
                                        }}
                                    >
                                        <Icon name="trash" />
                                    </button>
                                </div>
                            ))
                        )}
                    </section>

                    {/* Savings Goal Preview */}
                    <section className="panel" aria-labelledby="goalTitle">
                        <div className="panel-head">
                            <h2 id="goalTitle">{topVault ? topVault.account.name : t('cash.savings')}</h2>
                            {topVault && <span className="goal-pct">{vaultPct}%</span>}
                        </div>
                        {topVault ? (
                            <>
                                <div className="goal-amounts">
                                    <span>
                                        <strong>
                                            {formatMinor(
                                                topVault.balance_minor,
                                                topVault.account.currency,
                                                lang,
                                                currenciesMap,
                                            )}
                                        </strong>
                                    </span>
                                    <span style={{ color: 'var(--muted)' }}>
                                        {t('savings.minBalance')}:{' '}
                                        {formatMinor(
                                            topVault.effective_min_balance_minor,
                                            topVault.account.currency,
                                            lang,
                                            currenciesMap,
                                        )}
                                    </span>
                                </div>
                                <div
                                    className="goal-track"
                                    role="progressbar"
                                    aria-valuenow={vaultPct}
                                    aria-valuemin={0}
                                    aria-valuemax={100}
                                >
                                    <div className="goal-fill" style={{ width: `${vaultPct}%` }} />
                                </div>
                                <p className="goal-note">
                                    {t('savings.earned')}:{' '}
                                    {formatMinor(
                                        topVault.account.total_interest_earned_minor,
                                        topVault.account.currency,
                                        lang,
                                        currenciesMap,
                                    )}
                                </p>
                            </>
                        ) : (
                            <p className="goal-note">{t('savings.noVaultsPreview')}</p>
                        )}
                        <Link href="/savings" className="btn-ghost btn-sm" style={{ marginTop: 12, width: '100%' }}>
                            {t('savings.goToPage')}
                        </Link>
                    </section>
                </div>
            </div>

            {/* Transaction Receipt Modal */}
            <Modal open={Boolean(receiptModal)} onClose={() => setReceiptModal(null)} title={t('receipt.title')}>
                {receiptModal && (
                    <div>
                        <div className="sum-row" style={{ borderTop: 0 }}>
                            <span className="lab">{t('receipt.id')}</span>
                            <span className="val">#{receiptModal.transaction.id}</span>
                        </div>
                        <div className="sum-row">
                            <span className="lab">{t('receipt.kind')}</span>
                            <span className="val">{t(`kind.${receiptModal.transaction.kind}`)}</span>
                        </div>
                        <div className="sum-row">
                            <span className="lab">{t('common.date')}</span>
                            <span className="val">{formatDateTime(receiptModal.transaction.created_at, lang)}</span>
                        </div>
                        <div className="sum-row">
                            <span className="lab">{t('receipt.idempotency')}</span>
                            <span className="val" style={{ fontSize: '0.78rem' }}>
                                {receiptModal.transaction.idempotency_key}
                            </span>
                        </div>
                        <h3 style={{ fontSize: '0.96rem', margin: '14px 0 8px' }}>{t('receipt.entries')}</h3>
                        {receiptModal.entries.map((e) => (
                            <div className="sum-row" key={e.entry_id}>
                                <span className="lab">
                                    {e.account_name ?? e.account_type} ({e.direction})
                                </span>
                                <span className={`val ${e.direction === 'credit' ? 'pos' : ''}`}>
                                    {formatMinor(
                                        e.direction === 'credit' ? e.amount_minor : -e.amount_minor,
                                        e.currency,
                                        lang,
                                        currenciesMap,
                                        true,
                                    )}
                                </span>
                            </div>
                        ))}
                    </div>
                )}
            </Modal>

            {/* Add Bank Account Modal */}
            <Modal open={bankModalOpen} onClose={() => setBankModalOpen(false)} title={t('banks.add')}>
                <form onSubmit={(e) => void handleAddBankAccount(e)} noValidate>
                    {bankModalError && (
                        <p className="form-error" role="alert">
                            {bankModalError}
                        </p>
                    )}
                    <div className="field">
                        <label htmlFor="newBankName">{t('withdraw.bankName')}</label>
                        <input
                            id="newBankName"
                            type="text"
                            value={newBankName}
                            onChange={(e) => setNewBankName(e.target.value)}
                        />
                    </div>
                    <div className="field">
                        <label htmlFor="newBankHolder">{t('withdraw.holderName')}</label>
                        <input
                            id="newBankHolder"
                            type="text"
                            value={newBankHolder}
                            onChange={(e) => setNewBankHolder(e.target.value)}
                        />
                    </div>
                    <div className="form-grid2">
                        <div className="field">
                            <label htmlFor="newBankNum">{t('withdraw.accountNumber')}</label>
                            <input
                                id="newBankNum"
                                type="text"
                                value={newBankNumber}
                                onChange={(e) => setNewBankNumber(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="newBankCur">{t('common.currency')}</label>
                            <select
                                id="newBankCur"
                                value={newBankCurrency || userCurrency}
                                onChange={(e) => setNewBankCurrency(e.target.value)}
                            >
                                {currencies.map((c) => (
                                    <option key={c.code} value={c.code}>
                                        {c.code}
                                    </option>
                                ))}
                            </select>
                        </div>
                    </div>
                    <div className="field">
                        <label htmlFor="newBankIban">{t('withdraw.iban')}</label>
                        <input
                            id="newBankIban"
                            type="text"
                            value={newBankIban}
                            onChange={(e) => setNewBankIban(e.target.value)}
                        />
                    </div>
                    <div className="auth-between">
                        <label className="check-row">
                            <input
                                type="checkbox"
                                checked={newBankDefault}
                                onChange={(e) => setNewBankDefault(e.target.checked)}
                            />
                            <span>{t('banks.default')}</span>
                        </label>
                    </div>
                    <button type="submit" className="btn-primary" disabled={bankModalBusy}>
                        {bankModalBusy ? <span className="spinner" aria-hidden="true" /> : null}
                        <span>{t('common.save')}</span>
                    </button>
                </form>
            </Modal>
        </AppShell>
    );
}
