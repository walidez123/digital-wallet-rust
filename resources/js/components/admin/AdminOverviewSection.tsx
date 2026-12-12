import { useCallback, useEffect, useState } from 'react';
import { useAuth, usePreferences, useToast } from '../../context/AppProviders';
import { adminApi, ApiError } from '../../lib/api';
import { formatMinor } from '../../lib/format';
import type { CurrencyTreasurySummary, ReconciliationReport } from '../../types/wallet';
import type { AdminSectionId } from '../AdminShell';
import { Icon } from '../Icons';

interface AdminOverviewSectionProps {
    pendingDepositsCount: number;
    pendingWithdrawalsCount: number;
    openTicketsCount: number;
    onNavigate: (section: AdminSectionId) => void;
    onCountsChange: () => void;
}

export function AdminOverviewSection({
    pendingDepositsCount,
    pendingWithdrawalsCount,
    openTicketsCount,
    onNavigate,
    onCountsChange,
}: AdminOverviewSectionProps) {
    const { hasPermission, currenciesMap } = useAuth();
    const { lang } = usePreferences();
    const { showToast } = useToast();

    const [totalUsers, setTotalUsers] = useState<number | null>(null);
    const [frozenUsers, setFrozenUsers] = useState<number>(0);
    const [treasury, setTreasury] = useState<CurrencyTreasurySummary[]>([]);
    const [recon, setRecon] = useState<ReconciliationReport | null>(null);
    const [loading, setLoading] = useState(false);

    const loadOverview = useCallback(async () => {
        setLoading(true);
        try {
            const [uRes, tRes] = await Promise.all([
                hasPermission('users.view') ? adminApi.users() : Promise.resolve(null),
                hasPermission('treasury.view') ? adminApi.treasurySummary() : Promise.resolve(null),
            ]);
            if (uRes) {
                setTotalUsers(uRes.total ?? uRes.data.length);
                setFrozenUsers(uRes.data.filter((u) => u.status === 'frozen').length);
            }
            if (tRes) {
                setTreasury(tRes.treasury);
            }
            onCountsChange();
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        } finally {
            setLoading(false);
        }
    }, [hasPermission, onCountsChange, showToast]);

    useEffect(() => {
        void loadOverview();
    }, [loadOverview]);

    const runQuickReconcile = async () => {
        try {
            const res = await adminApi.reconcileLedger();
            setRecon(res.reconciliation);
            showToast(
                res.reconciliation.is_healthy
                    ? `Ledger healthy (${res.reconciliation.accounts_checked} accounts checked).`
                    : 'Ledger discrepancy detected!',
                res.reconciliation.is_healthy ? 'default' : 'error',
            );
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to reconcile ledger.', 'error');
        }
    };

    return (
        <>
            <header className="topbar" style={{ marginBottom: 4 }}>
                <div className="topbar-text">
                    <h1>Operations Overview</h1>
                    <p className="sub">Moderation queues, platform liquidity, and system health at a glance.</p>
                </div>
                <div className="topbar-actions">
                    <button
                        type="button"
                        className="btn-ghost btn-sm"
                        disabled={loading}
                        onClick={() => void loadOverview()}
                    >
                        <Icon name="refresh" />
                        <span>Refresh</span>
                    </button>
                    {hasPermission('treasury.view') && (
                        <button type="button" className="btn-primary btn-sm" onClick={() => void runQuickReconcile()}>
                            <Icon name="shield" />
                            <span>Reconcile Ledger</span>
                        </button>
                    )}
                </div>
            </header>

            <div className="admin-kpi-grid">
                {hasPermission('deposits.review') && (
                    <button type="button" className="admin-kpi-card" onClick={() => onNavigate('deposits')}>
                        <small>Pending Deposits</small>
                        <strong>{pendingDepositsCount}</strong>
                        <span
                            className={`dw-badge ${pendingDepositsCount > 0 ? 'dw-badge--warn' : 'dw-badge--success'}`}
                        >
                            {pendingDepositsCount > 0 ? 'Needs review' : 'Queue clear'}
                        </span>
                    </button>
                )}
                {hasPermission('withdrawals.review') && (
                    <button type="button" className="admin-kpi-card" onClick={() => onNavigate('withdrawals')}>
                        <small>Pending Withdrawals</small>
                        <strong>{pendingWithdrawalsCount}</strong>
                        <span
                            className={`dw-badge ${
                                pendingWithdrawalsCount > 0 ? 'dw-badge--warn' : 'dw-badge--success'
                            }`}
                        >
                            {pendingWithdrawalsCount > 0 ? 'Awaiting payout' : 'Queue clear'}
                        </span>
                    </button>
                )}
                {hasPermission('support.manage') && (
                    <button type="button" className="admin-kpi-card" onClick={() => onNavigate('support')}>
                        <small>Open Support Tickets</small>
                        <strong>{openTicketsCount}</strong>
                        <span className={`dw-badge ${openTicketsCount > 0 ? 'dw-badge--warn' : 'dw-badge--success'}`}>
                            {openTicketsCount > 0 ? 'Active queue' : 'All resolved'}
                        </span>
                    </button>
                )}
                {hasPermission('users.view') && (
                    <button type="button" className="admin-kpi-card" onClick={() => onNavigate('users')}>
                        <small>Registered Users</small>
                        <strong>{totalUsers ?? '—'}</strong>
                        <span className={`dw-badge ${frozenUsers > 0 ? 'dw-badge--danger' : 'dw-badge--success'}`}>
                            {frozenUsers} frozen
                        </span>
                    </button>
                )}
            </div>

            {recon && (
                <div className={`dw-alert ${recon.is_healthy ? 'dw-alert--info' : 'dw-alert--danger'}`}>
                    <span className="dw-alert-body">
                        <Icon name="shield" />
                        <span>
                            Reconciliation: {recon.accounts_checked} accounts checked · Unbalanced tx:{' '}
                            {recon.unbalanced_transactions.length} · Mismatches: {recon.account_mismatches.length}
                        </span>
                    </span>
                    <button type="button" className="btn-ghost btn-sm" onClick={() => onNavigate('treasury')}>
                        View Treasury
                    </button>
                </div>
            )}

            {hasPermission('treasury.view') && treasury.length > 0 && (
                <section className="panel">
                    <div className="panel-head">
                        <h2>Treasury & Liabilities Snapshot</h2>
                        <button
                            type="button"
                            className="btn-ghost btn-sm"
                            style={{ marginInlineStart: 'auto' }}
                            onClick={() => onNavigate('treasury')}
                        >
                            Full Treasury
                        </button>
                    </div>
                    <div className="dw-table-wrap">
                        <table className="dw-table">
                            <thead>
                                <tr>
                                    <th>Currency</th>
                                    <th>User Main</th>
                                    <th>User Savings</th>
                                    <th>Withdrawal Holds</th>
                                    <th>Fee Revenue</th>
                                    <th>FX Spread</th>
                                </tr>
                            </thead>
                            <tbody>
                                {treasury.map((row) => (
                                    <tr key={row.currency}>
                                        <td>
                                            <strong>{row.currency}</strong>
                                        </td>
                                        <td>
                                            {formatMinor(
                                                row.user_main_liabilities_minor,
                                                row.currency,
                                                lang,
                                                currenciesMap,
                                            )}
                                        </td>
                                        <td>
                                            {formatMinor(
                                                row.user_savings_liabilities_minor,
                                                row.currency,
                                                lang,
                                                currenciesMap,
                                            )}
                                        </td>
                                        <td>
                                            {formatMinor(
                                                row.user_withdrawal_hold_liabilities_minor,
                                                row.currency,
                                                lang,
                                                currenciesMap,
                                            )}
                                        </td>
                                        <td>{formatMinor(row.fee_revenue_minor, row.currency, lang, currenciesMap)}</td>
                                        <td>{formatMinor(row.fx_spread_minor, row.currency, lang, currenciesMap)}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                </section>
            )}
        </>
    );
}
