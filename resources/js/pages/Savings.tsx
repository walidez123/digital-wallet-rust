import React, { useCallback, useEffect, useState } from 'react';
import { Head, Link } from '@inertiajs/react';
import { AppShell } from '../components/AppShell';
import { Icon } from '../components/Icons';
import { Modal } from '../components/Modal';
import { useAuth, usePreferences, useToast } from '../context/AppProviders';
import { ApiError, newIdempotencyKey, savingsApi, walletApi } from '../lib/api';
import { bpsToPercent, formatDate, formatMinor, getMinorDigits, parseToMinor } from '../lib/format';
import type { SavingsAccountView, SavingsInterestPayout, SavingsPlanView } from '../types/wallet';

export default function Savings() {
    const { user, currenciesMap } = useAuth();
    const { lang, t } = usePreferences();
    const { showToast } = useToast();

    const [plans, setPlans] = useState<SavingsPlanView[]>([]);
    const [accounts, setAccounts] = useState<SavingsAccountView[]>([]);
    const [mainBalanceMinor, setMainBalanceMinor] = useState(0);
    const [loading, setLoading] = useState(true);

    // Open vault modal
    const [openPlan, setOpenPlan] = useState<SavingsPlanView | null>(null);
    const [vaultName, setVaultName] = useState('');
    const [initialDeposit, setInitialDeposit] = useState('');
    const [openError, setOpenError] = useState('');
    const [openBusy, setOpenBusy] = useState(false);

    // Fund / Withdraw modal
    const [transferTarget, setTransferTarget] = useState<{
        mode: 'fund' | 'withdraw';
        vault: SavingsAccountView;
    } | null>(null);
    const [transferAmount, setTransferAmount] = useState('');
    const [transferError, setTransferError] = useState('');
    const [transferBusy, setTransferBusy] = useState(false);

    // Payouts modal
    const [payoutsVault, setPayoutsVault] = useState<SavingsAccountView | null>(null);
    const [payouts, setPayouts] = useState<SavingsInterestPayout[]>([]);

    const userCurrency = user?.default_currency ?? 'USD';
    const userDigits = getMinorDigits(userCurrency, currenciesMap);
    const isFrozen = user?.status === 'frozen';

    const loadAll = useCallback(async () => {
        if (!user || !user.email_verified) {
            return;
        }
        setLoading(true);
        try {
            const [pRes, aRes, wRes] = await Promise.all([
                savingsApi.plans(),
                savingsApi.accounts(),
                walletApi.summary(),
            ]);
            setPlans(pRes.plans);
            setAccounts(aRes.accounts);
            setMainBalanceMinor(wRes.wallet.main_balance_minor);
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        } finally {
            setLoading(false);
        }
    }, [user, showToast]);

    useEffect(() => {
        void loadAll();
    }, [loadAll]);

    const handleOpenVault = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!openPlan) {
            return;
        }
        setOpenError('');
        if (!vaultName.trim()) {
            setOpenError('Enter a name for your vault.');
            return;
        }
        let initMinor: number | undefined;
        if (initialDeposit.trim()) {
            const parsed = parseToMinor(initialDeposit, userDigits);
            if (!parsed) {
                setOpenError('Invalid initial deposit amount.');
                return;
            }
            initMinor = parsed;
        }
        setOpenBusy(true);
        try {
            await savingsApi.openAccount({
                savings_plan_id: openPlan.plan.id,
                name: vaultName.trim(),
                initial_deposit_minor: initMinor,
                idempotency_key: newIdempotencyKey(),
            });
            showToast('Savings vault opened.');
            setOpenPlan(null);
            setVaultName('');
            setInitialDeposit('');
            await loadAll();
        } catch (err) {
            setOpenError(err instanceof ApiError ? err.message : 'Unable to open vault.');
        } finally {
            setOpenBusy(false);
        }
    };

    const handleFundOrWithdraw = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!transferTarget) {
            return;
        }
        setTransferError('');
        const digits = getMinorDigits(transferTarget.vault.account.currency, currenciesMap);
        const amountMinor = parseToMinor(transferAmount, digits);
        if (!amountMinor) {
            setTransferError('Enter a valid amount.');
            return;
        }
        setTransferBusy(true);
        try {
            if (transferTarget.mode === 'fund') {
                await savingsApi.fundAccount(transferTarget.vault.account.id, amountMinor, newIdempotencyKey());
                showToast('Vault funded.');
            } else {
                await savingsApi.withdrawAccount(transferTarget.vault.account.id, amountMinor, newIdempotencyKey());
                showToast('Withdrawn to main wallet.');
            }
            setTransferTarget(null);
            setTransferAmount('');
            await loadAll();
        } catch (err) {
            setTransferError(err instanceof ApiError ? err.message : 'Operation failed.');
        } finally {
            setTransferBusy(false);
        }
    };

    const handleCloseVault = async (vault: SavingsAccountView) => {
        try {
            await savingsApi.closeAccount(vault.account.id);
            showToast('Vault closed and balance returned to main wallet.');
            await loadAll();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to close vault.', 'error');
        }
    };

    const openPayoutHistory = async (vault: SavingsAccountView) => {
        setPayoutsVault(vault);
        try {
            const res = await savingsApi.accountPayouts(vault.account.id);
            setPayouts(res.data);
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to load payouts.', 'error');
        }
    };

    return (
        <AppShell>
            <Head title={`${t('savings.title')} — ${t('brand')}`} />
            <div className="page-head">
                <Link className="back-link" href="/">
                    <Icon name="arrow-left" />
                    <span>{t('common.backDashboard')}</span>
                </Link>
                <span className="spacer" />
                <span className="dw-pill">
                    {t('cash.main')}: {formatMinor(mainBalanceMinor, userCurrency, lang, currenciesMap)}
                </span>
            </div>

            <header className="topbar">
                <div className="topbar-text">
                    <h1>{t('savings.title')}</h1>
                    <p className="sub">{t('savings.sub')}</p>
                </div>
                <button type="button" className="btn-ghost btn-sm" disabled={loading} onClick={() => void loadAll()}>
                    <Icon name="refresh" />
                    <span>{t('common.refresh')}</span>
                </button>
            </header>

            {/* Available Plans */}
            <section style={{ marginBottom: 24 }}>
                <div className="panel-head">
                    <h2>{t('savings.plansTitle')}</h2>
                </div>
                <div className="cards-grid">
                    {plans.map((pv) => (
                        <article
                            className="panel"
                            key={pv.plan.id}
                            style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
                        >
                            <div className="panel-head" style={{ marginBottom: 4 }}>
                                <h3>{pv.plan.name}</h3>
                                <span className="dw-pill">
                                    {bpsToPercent(pv.plan.annual_interest_rate_bps, lang)} {t('savings.apy')}
                                </span>
                            </div>
                            {pv.plan.description && (
                                <p style={{ color: 'var(--muted)', fontSize: '0.88rem' }}>{pv.plan.description}</p>
                            )}
                            <div className="sum-row" style={{ padding: '8px 0', borderTop: 0 }}>
                                <span className="lab">{t('savings.frequency')}</span>
                                <span className="val" style={{ textTransform: 'capitalize' }}>
                                    {pv.plan.payout_frequency}
                                </span>
                            </div>
                            <div className="sum-row" style={{ padding: '8px 0' }}>
                                <span className="lab">{t('savings.minBalance')}</span>
                                <span className="val">
                                    {formatMinor(pv.effective_min_balance_minor, pv.currency, lang, currenciesMap)}
                                </span>
                            </div>
                            <div className="sum-row" style={{ padding: '8px 0' }}>
                                <span className="lab">{t('savings.adminShare')}</span>
                                <span className="val">{bpsToPercent(pv.plan.admin_share_bps, lang)}</span>
                            </div>
                            <button
                                type="button"
                                className="btn-primary"
                                style={{ marginTop: 'auto' }}
                                disabled={isFrozen}
                                onClick={() => {
                                    setOpenPlan(pv);
                                    setOpenError('');
                                }}
                            >
                                <Icon name="plus" />
                                <span>{t('savings.openVault')}</span>
                            </button>
                        </article>
                    ))}
                </div>
            </section>

            {/* User Vaults */}
            <section>
                <div className="panel-head">
                    <h2>{t('savings.vaultsTitle')}</h2>
                </div>
                {accounts.length === 0 ? (
                    <div className="panel">
                        <p className="tx-empty">{t('savings.empty')}</p>
                    </div>
                ) : (
                    <div className="cards-grid">
                        {accounts.map((v) => {
                            const pct =
                                v.effective_min_balance_minor > 0
                                    ? Math.min(100, Math.round((v.balance_minor / v.effective_min_balance_minor) * 100))
                                    : 100;
                            const isActive = v.account.status === 'active';
                            return (
                                <article className="panel" key={v.account.id}>
                                    <div className="panel-head">
                                        <h3>{v.account.name}</h3>
                                        <span className={`dw-badge ${isActive ? 'dw-badge--success' : ''}`}>
                                            {v.account.status}
                                        </span>
                                    </div>
                                    <div style={{ fontSize: '1.55rem', fontWeight: 800, marginBottom: 6 }}>
                                        {formatMinor(v.balance_minor, v.account.currency, lang, currenciesMap)}
                                    </div>
                                    <div style={{ color: 'var(--muted)', fontSize: '0.82rem', marginBottom: 12 }}>
                                        {v.plan.name} · {bpsToPercent(v.plan.annual_interest_rate_bps, lang)}{' '}
                                        {t('savings.apy')}
                                    </div>

                                    <div className="goal-track" style={{ marginBottom: 10 }}>
                                        <div className="goal-fill" style={{ width: `${pct}%` }} />
                                    </div>

                                    <div className="sum-row" style={{ padding: '8px 0', borderTop: 0 }}>
                                        <span className="lab">{t('savings.minBalance')}</span>
                                        <span className="val">
                                            {formatMinor(
                                                v.effective_min_balance_minor,
                                                v.account.currency,
                                                lang,
                                                currenciesMap,
                                            )}
                                        </span>
                                    </div>
                                    <div className="sum-row" style={{ padding: '8px 0' }}>
                                        <span className="lab">{t('savings.earned')}</span>
                                        <span className="val pos">
                                            {formatMinor(
                                                v.account.total_interest_earned_minor,
                                                v.account.currency,
                                                lang,
                                                currenciesMap,
                                            )}
                                        </span>
                                    </div>
                                    <div className="sum-row" style={{ padding: '8px 0' }}>
                                        <span className="lab">{t('savings.nextPayout')}</span>
                                        <span className="val">{formatDate(v.account.next_payout_at, lang)}</span>
                                    </div>

                                    <div className="btn-row" style={{ marginTop: 12 }}>
                                        {isActive && (
                                            <>
                                                <button
                                                    type="button"
                                                    className="btn-primary btn-sm"
                                                    disabled={isFrozen}
                                                    onClick={() => {
                                                        setTransferTarget({ mode: 'fund', vault: v });
                                                        setTransferError('');
                                                    }}
                                                >
                                                    {t('savings.fund')}
                                                </button>
                                                <button
                                                    type="button"
                                                    className="btn-ghost btn-sm"
                                                    disabled={isFrozen || v.balance_minor <= 0}
                                                    onClick={() => {
                                                        setTransferTarget({ mode: 'withdraw', vault: v });
                                                        setTransferError('');
                                                    }}
                                                >
                                                    {t('savings.withdraw')}
                                                </button>
                                            </>
                                        )}
                                        <button
                                            type="button"
                                            className="btn-ghost btn-sm"
                                            onClick={() => void openPayoutHistory(v)}
                                        >
                                            {t('savings.payouts')}
                                        </button>
                                        {isActive && (
                                            <button
                                                type="button"
                                                className="btn-danger btn-sm"
                                                style={{ width: 'auto' }}
                                                disabled={isFrozen}
                                                onClick={() => void handleCloseVault(v)}
                                            >
                                                {t('savings.closeVault')}
                                            </button>
                                        )}
                                    </div>
                                </article>
                            );
                        })}
                    </div>
                )}
            </section>

            {/* Open Vault Modal */}
            <Modal
                open={Boolean(openPlan)}
                onClose={() => setOpenPlan(null)}
                title={`${t('savings.openVault')} — ${openPlan?.plan.name ?? ''}`}
            >
                <form onSubmit={(e) => void handleOpenVault(e)} noValidate>
                    {openError && (
                        <p className="form-error" role="alert">
                            {openError}
                        </p>
                    )}
                    <div className="field">
                        <label htmlFor="vaultName">{t('savings.vaultName')}</label>
                        <input
                            id="vaultName"
                            type="text"
                            placeholder="Emergency Fund"
                            value={vaultName}
                            onChange={(e) => setVaultName(e.target.value)}
                        />
                    </div>
                    <div className="field">
                        <label htmlFor="vaultInitDep">{t('savings.initialDeposit')}</label>
                        <div className="amount-wrap">
                            <input
                                id="vaultInitDep"
                                type="text"
                                inputMode="decimal"
                                placeholder="0.00"
                                value={initialDeposit}
                                onChange={(e) => setInitialDeposit(e.target.value)}
                            />
                            <span className="cur">{userCurrency}</span>
                        </div>
                    </div>
                    <button type="submit" className="btn-primary" disabled={openBusy}>
                        {openBusy ? <span className="spinner" aria-hidden="true" /> : null}
                        <span>{t('savings.openVault')}</span>
                    </button>
                </form>
            </Modal>

            {/* Fund / Withdraw Modal */}
            <Modal
                open={Boolean(transferTarget)}
                onClose={() => setTransferTarget(null)}
                title={
                    transferTarget
                        ? `${transferTarget.mode === 'fund' ? t('savings.fund') : t('savings.withdraw')} — ${
                              transferTarget.vault.account.name
                          }`
                        : ''
                }
            >
                <form onSubmit={(e) => void handleFundOrWithdraw(e)} noValidate>
                    {transferError && (
                        <p className="form-error" role="alert">
                            {transferError}
                        </p>
                    )}
                    <div className="field">
                        <label htmlFor="savTransferAmt">{t('common.amount')}</label>
                        <div className="amount-wrap">
                            <input
                                id="savTransferAmt"
                                type="text"
                                inputMode="decimal"
                                placeholder="0.00"
                                value={transferAmount}
                                onChange={(e) => setTransferAmount(e.target.value)}
                            />
                            <span className="cur">{transferTarget?.vault.account.currency ?? userCurrency}</span>
                        </div>
                    </div>
                    <button type="submit" className="btn-primary" disabled={transferBusy}>
                        {transferBusy ? <span className="spinner" aria-hidden="true" /> : null}
                        <span>{transferTarget?.mode === 'fund' ? t('savings.fund') : t('savings.withdraw')}</span>
                    </button>
                </form>
            </Modal>

            {/* Payout History Modal */}
            <Modal
                open={Boolean(payoutsVault)}
                onClose={() => setPayoutsVault(null)}
                title={`${t('savings.payouts')} — ${payoutsVault?.account.name ?? ''}`}
            >
                {payouts.length === 0 ? (
                    <p className="tx-empty">No interest payouts recorded yet.</p>
                ) : (
                    payouts.map((p) => (
                        <div className="sum-row" key={p.id}>
                            <div>
                                <div style={{ fontWeight: 700 }}>{p.period_key}</div>
                                <div style={{ fontSize: '0.78rem', color: 'var(--muted)' }}>{p.status}</div>
                            </div>
                            <span className="val pos">
                                {formatMinor(p.user_net_minor, p.currency, lang, currenciesMap, true)}
                            </span>
                        </div>
                    ))
                )}
            </Modal>
        </AppShell>
    );
}
