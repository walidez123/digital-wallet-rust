import { useCallback, useEffect, useState } from 'react';
import { useAuth, usePreferences, useToast } from '../../context/AppProviders';
import { adminApi, ApiError } from '../../lib/api';
import { formatDateTime, formatMinor } from '../../lib/format';
import type { CurrencyTreasurySummary, ReconciliationReport } from '../../types/wallet';
import { Icon } from '../Icons';

export function AdminTreasurySection() {
    const { currenciesMap } = useAuth();
    const { lang } = usePreferences();
    const { showToast } = useToast();

    const [treasury, setTreasury] = useState<CurrencyTreasurySummary[]>([]);
    const [recon, setRecon] = useState<ReconciliationReport | null>(null);
    const [reconciling, setReconciling] = useState(false);

    const loadTreasury = useCallback(async () => {
        try {
            const res = await adminApi.treasurySummary();
            setTreasury(res.treasury);
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        }
    }, [showToast]);

    useEffect(() => {
        void loadTreasury();
    }, [loadTreasury]);

    const handleReconcile = async () => {
        setReconciling(true);
        try {
            const res = await adminApi.reconcileLedger();
            setRecon(res.reconciliation);
            showToast(
                res.reconciliation.is_healthy
                    ? 'Ledger reconciliation passed with zero discrepancies.'
                    : 'Ledger discrepancies detected!',
                res.reconciliation.is_healthy ? 'default' : 'error',
            );
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to reconcile ledger.', 'error');
        } finally {
            setReconciling(false);
        }
    };

    return (
        <>
            <header className="topbar" style={{ marginBottom: 4 }}>
                <div className="topbar-text">
                    <h1>Treasury & Ledger Reconciliation</h1>
                    <p className="sub">
                        Monitor liabilities, platform revenue, clearing pools, and verify double-entry ledger integrity.
                    </p>
                </div>
                <div className="topbar-actions">
                    <button type="button" className="btn-ghost btn-sm" onClick={() => void loadTreasury()}>
                        <Icon name="refresh" />
                        <span>Refresh</span>
                    </button>
                    <button
                        type="button"
                        className="btn-primary btn-sm"
                        disabled={reconciling}
                        onClick={() => void handleReconcile()}
                    >
                        {reconciling ? <span className="spinner" aria-hidden="true" /> : <Icon name="shield" />}
                        <span>Run Reconciliation</span>
                    </button>
                </div>
            </header>

            <section className="panel">
                <div className="panel-head">
                    <h2>Per-Currency Balances</h2>
                </div>
                {treasury.length === 0 ? (
                    <p className="tx-empty">No ledger accounts recorded yet.</p>
                ) : (
                    <div className="dw-table-wrap">
                        <table className="dw-table">
                            <thead>
                                <tr>
                                    <th>Currency</th>
                                    <th>Main Liabilities</th>
                                    <th>Savings Liabilities</th>
                                    <th>Withdrawal Holds</th>
                                    <th>Fee Revenue</th>
                                    <th>Interest Revenue</th>
                                    <th>FX Spread</th>
                                    <th>Clearing / Pool</th>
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
                                        <td>
                                            {formatMinor(row.interest_revenue_minor, row.currency, lang, currenciesMap)}
                                        </td>
                                        <td>{formatMinor(row.fx_spread_minor, row.currency, lang, currenciesMap)}</td>
                                        <td style={{ fontSize: '0.76rem', color: 'var(--muted)' }}>
                                            Dep:{' '}
                                            {formatMinor(row.deposit_clearing_minor, row.currency, lang, currenciesMap)}{' '}
                                            · Wd:{' '}
                                            {formatMinor(
                                                row.withdrawal_clearing_minor,
                                                row.currency,
                                                lang,
                                                currenciesMap,
                                            )}{' '}
                                            · FX:{' '}
                                            {formatMinor(row.fx_clearing_minor, row.currency, lang, currenciesMap)}
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}
            </section>

            {recon && (
                <section className="panel">
                    <div className="panel-head">
                        <h2>Reconciliation Report</h2>
                        <span
                            className={`dw-badge ${recon.is_healthy ? 'dw-badge--success' : 'dw-badge--danger'}`}
                            style={{ marginInlineStart: 'auto' }}
                        >
                            {recon.is_healthy ? 'Healthy' : 'Issues Detected'}
                        </span>
                    </div>
                    <p style={{ color: 'var(--muted)', fontSize: '0.88rem', marginBottom: 12 }}>
                        Checked {recon.accounts_checked} accounts at {formatDateTime(recon.checked_at, lang)}.
                        Unbalanced transactions: {recon.unbalanced_transactions.length} · Account mismatches:{' '}
                        {recon.account_mismatches.length} · Currency imbalances: {recon.currency_imbalances.length}.
                    </p>
                    {!recon.is_healthy && <pre className="admin-json-pre">{JSON.stringify(recon, null, 2)}</pre>}
                </section>
            )}
        </>
    );
}
