import React, { useCallback, useEffect, useState } from 'react';
import { usePreferences, useToast } from '../../context/AppProviders';
import { adminApi, ApiError } from '../../lib/api';
import { formatDateTime, minorToMajor, parseToMinor } from '../../lib/format';
import type { DepositBankInstruction, WalletSettingRevision } from '../../types/wallet';
import { Icon } from '../Icons';

export function AdminSettingsSection() {
    const { lang } = usePreferences();
    const { showToast } = useToast();

    const [p2pFeeBps, setP2pFeeBps] = useState('50');
    const [wdFeeBps, setWdFeeBps] = useState('100');
    const [wdFixedUsd, setWdFixedUsd] = useState('1.00');
    const [dailyLimitUsd, setDailyLimitUsd] = useState('1000');
    const [monthlyLimitUsd, setMonthlyLimitUsd] = useState('10000');
    const [savingsApyBps, setSavingsApyBps] = useState('500');
    const [adminShareBps, setAdminShareBps] = useState('2000');
    const [savingsMinUsd, setSavingsMinUsd] = useState('10');
    const [banks, setBanks] = useState<DepositBankInstruction[]>([]);
    const [reason, setReason] = useState('');
    const [revisions, setRevisions] = useState<WalletSettingRevision[]>([]);
    const [saving, setSaving] = useState(false);
    const [error, setError] = useState('');

    const loadAll = useCallback(async () => {
        try {
            const [sRes, rRes] = await Promise.all([adminApi.settings(), adminApi.settingRevisions()]);
            const s = sRes.settings;
            setP2pFeeBps(String(s.p2p_fee_bps));
            setWdFeeBps(String(s.withdrawal_fee_bps));
            setWdFixedUsd(String(minorToMajor(s.withdrawal_fixed_fee_minor, 2)));
            setDailyLimitUsd(String(minorToMajor(s.daily_limit_usd_minor, 2)));
            setMonthlyLimitUsd(String(minorToMajor(s.monthly_limit_usd_minor, 2)));
            setSavingsApyBps(String(s.savings_default_apy_bps));
            setAdminShareBps(String(s.admin_interest_share_bps));
            setSavingsMinUsd(String(minorToMajor(s.savings_min_balance_usd_minor, 2)));
            setBanks(Array.isArray(s.deposit_bank_accounts_json) ? s.deposit_bank_accounts_json : []);
            setRevisions(rRes.data);
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        }
    }, [showToast]);

    useEffect(() => {
        void loadAll();
    }, [loadAll]);

    const addBankRow = () => {
        setBanks((prev) => [
            ...prev,
            { bank_name: '', account_name: '', account_number: '', iban: '', currency: 'USD' },
        ]);
    };

    const updateBankField = (idx: number, field: keyof DepositBankInstruction, val: string) => {
        setBanks((prev) => prev.map((b, i) => (i === idx ? { ...b, [field]: val } : b)));
    };

    const removeBankRow = (idx: number) => {
        setBanks((prev) => prev.filter((_, i) => i !== idx));
    };

    const handleSave = async (e: React.FormEvent) => {
        e.preventDefault();
        setError('');
        const wdFixedMinor = parseToMinor(wdFixedUsd, 2) ?? 0;
        const dailyMinor = parseToMinor(dailyLimitUsd, 2) ?? 0;
        const monthlyMinor = parseToMinor(monthlyLimitUsd, 2) ?? 0;
        const savMinMinor = parseToMinor(savingsMinUsd, 2) ?? 0;

        setSaving(true);
        try {
            await adminApi.updateSettings({
                p2p_fee_bps: Number.parseInt(p2pFeeBps, 10) || 0,
                withdrawal_fee_bps: Number.parseInt(wdFeeBps, 10) || 0,
                withdrawal_fixed_fee_minor: wdFixedMinor,
                daily_limit_usd_minor: dailyMinor,
                monthly_limit_usd_minor: monthlyMinor,
                savings_default_apy_bps: Number.parseInt(savingsApyBps, 10) || 0,
                admin_interest_share_bps: Number.parseInt(adminShareBps, 10) || 0,
                savings_min_balance_usd_minor: savMinMinor,
                deposit_bank_accounts: banks,
                reason: reason.trim() || undefined,
            });
            setReason('');
            showToast('Platform settings updated.');
            await loadAll();
        } catch (err) {
            setError(err instanceof ApiError ? err.message : 'Unable to save settings.');
        } finally {
            setSaving(false);
        }
    };

    return (
        <>
            <header className="topbar" style={{ marginBottom: 4 }}>
                <div className="topbar-text">
                    <h1>Platform Settings & Deposit Banks</h1>
                    <p className="sub">
                        Configure global transfer/withdrawal fees, USD outgoing limits, savings defaults, and company
                        clearing accounts.
                    </p>
                </div>
                <button type="button" className="btn-ghost btn-sm" onClick={() => void loadAll()}>
                    <Icon name="refresh" />
                    <span>Refresh</span>
                </button>
            </header>

            <form onSubmit={(e) => void handleSave(e)} className="col" noValidate>
                {error && (
                    <p className="form-error" role="alert">
                        {error}
                    </p>
                )}

                <section className="panel">
                    <div className="panel-head">
                        <h2>Fees & Limits</h2>
                    </div>
                    <div className="form-grid2">
                        <div className="field">
                            <label htmlFor="setP2pFee">P2P transfer fee (bps, 100 = 1%)</label>
                            <input
                                id="setP2pFee"
                                type="number"
                                value={p2pFeeBps}
                                onChange={(e) => setP2pFeeBps(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="setWdFee">Withdrawal fee (bps, 100 = 1%)</label>
                            <input
                                id="setWdFee"
                                type="number"
                                value={wdFeeBps}
                                onChange={(e) => setWdFeeBps(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="setWdFixed">Withdrawal fixed fee (USD)</label>
                            <input
                                id="setWdFixed"
                                type="text"
                                inputMode="decimal"
                                value={wdFixedUsd}
                                onChange={(e) => setWdFixedUsd(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="setDaily">Global daily limit (USD)</label>
                            <input
                                id="setDaily"
                                type="text"
                                inputMode="decimal"
                                value={dailyLimitUsd}
                                onChange={(e) => setDailyLimitUsd(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="setMonthly">Global monthly limit (USD)</label>
                            <input
                                id="setMonthly"
                                type="text"
                                inputMode="decimal"
                                value={monthlyLimitUsd}
                                onChange={(e) => setMonthlyLimitUsd(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="setSavMin">Savings min balance (USD)</label>
                            <input
                                id="setSavMin"
                                type="text"
                                inputMode="decimal"
                                value={savingsMinUsd}
                                onChange={(e) => setSavingsMinUsd(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="setSavApy">Default savings APY (bps)</label>
                            <input
                                id="setSavApy"
                                type="number"
                                value={savingsApyBps}
                                onChange={(e) => setSavingsApyBps(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="setAdminShare">Admin interest share (bps)</label>
                            <input
                                id="setAdminShare"
                                type="number"
                                value={adminShareBps}
                                onChange={(e) => setAdminShareBps(e.target.value)}
                            />
                        </div>
                    </div>
                </section>

                <section className="panel">
                    <div className="panel-head">
                        <h2>Company Deposit Bank Accounts</h2>
                        <button
                            type="button"
                            className="btn-ghost btn-sm"
                            style={{ marginInlineStart: 'auto' }}
                            onClick={addBankRow}
                        >
                            <Icon name="plus" />
                            <span>Add Bank Account</span>
                        </button>
                    </div>
                    {banks.length === 0 ? (
                        <p className="tx-empty">No company bank accounts configured.</p>
                    ) : (
                        banks.map((b, idx) => (
                            <div
                                key={idx}
                                className="quote-box"
                                style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
                            >
                                <div className="form-grid2">
                                    <div className="field" style={{ marginBottom: 0 }}>
                                        <label>Bank name</label>
                                        <input
                                            type="text"
                                            value={b.bank_name}
                                            onChange={(e) => updateBankField(idx, 'bank_name', e.target.value)}
                                        />
                                    </div>
                                    <div className="field" style={{ marginBottom: 0 }}>
                                        <label>Account name</label>
                                        <input
                                            type="text"
                                            value={b.account_name}
                                            onChange={(e) => updateBankField(idx, 'account_name', e.target.value)}
                                        />
                                    </div>
                                    <div className="field" style={{ marginBottom: 0 }}>
                                        <label>Account number</label>
                                        <input
                                            type="text"
                                            value={b.account_number}
                                            onChange={(e) => updateBankField(idx, 'account_number', e.target.value)}
                                        />
                                    </div>
                                    <div className="field" style={{ marginBottom: 0 }}>
                                        <label>IBAN</label>
                                        <input
                                            type="text"
                                            value={b.iban}
                                            onChange={(e) => updateBankField(idx, 'iban', e.target.value)}
                                        />
                                    </div>
                                </div>
                                <div className="btn-row">
                                    <div className="field" style={{ marginBottom: 0, width: 120 }}>
                                        <label>Currency</label>
                                        <input
                                            type="text"
                                            maxLength={3}
                                            value={b.currency}
                                            onChange={(e) =>
                                                updateBankField(idx, 'currency', e.target.value.toUpperCase())
                                            }
                                        />
                                    </div>
                                    <button
                                        type="button"
                                        className="btn-danger btn-sm"
                                        style={{ width: 'auto', marginInlineStart: 'auto', alignSelf: 'flex-end' }}
                                        onClick={() => removeBankRow(idx)}
                                    >
                                        <Icon name="trash" />
                                        <span>Remove</span>
                                    </button>
                                </div>
                            </div>
                        ))
                    )}

                    <div className="field" style={{ marginTop: 14 }}>
                        <label htmlFor="setReason">Change reason (optional, recorded in revision log)</label>
                        <input
                            id="setReason"
                            type="text"
                            placeholder="e.g. Updated Q4 withdrawal fee and Nile Bank IBAN"
                            value={reason}
                            onChange={(e) => setReason(e.target.value)}
                        />
                    </div>

                    <button type="submit" className="btn-primary" disabled={saving}>
                        {saving ? <span className="spinner" aria-hidden="true" /> : null}
                        <span>Save All Settings</span>
                    </button>
                </section>
            </form>

            {revisions.length > 0 && (
                <section className="panel">
                    <div className="panel-head">
                        <h2>Settings Revision History</h2>
                    </div>
                    {revisions.slice(0, 10).map((rev) => (
                        <div className="sum-row" key={rev.id}>
                            <div>
                                <strong>Revision #{rev.id}</strong>
                                <div style={{ fontSize: '0.8rem', color: 'var(--muted)' }}>
                                    {rev.reason || 'No reason provided'} · By User #{rev.changed_by_user_id ?? 'system'}
                                </div>
                            </div>
                            <span style={{ fontSize: '0.8rem', color: 'var(--muted)' }}>
                                {formatDateTime(rev.created_at, lang)}
                            </span>
                        </div>
                    ))}
                </section>
            )}
        </>
    );
}
