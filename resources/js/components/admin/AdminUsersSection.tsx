import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { useAuth, usePreferences, useToast } from '../../context/AppProviders';
import { adminApi, ApiError } from '../../lib/api';
import { formatDate, formatMinor, minorToMajor, parseToMinor } from '../../lib/format';
import type { AdminUserRecord } from '../../types/wallet';
import { Icon } from '../Icons';
import { Modal } from '../Modal';

export function AdminUsersSection() {
    const { hasPermission, currenciesMap } = useAuth();
    const { lang } = usePreferences();
    const { showToast } = useToast();

    const [users, setUsers] = useState<AdminUserRecord[]>([]);
    const [search, setSearch] = useState('');
    const [statusFilter, setStatusFilter] = useState<'all' | 'active' | 'frozen' | 'deactivated'>('all');
    const [loading, setLoading] = useState(false);

    // Freeze modal
    const [freezeTarget, setFreezeTarget] = useState<AdminUserRecord | null>(null);
    const [freezeReason, setFreezeReason] = useState('');
    const [freezeBusy, setFreezeBusy] = useState(false);

    // Limits modal
    const [limitsTarget, setLimitsTarget] = useState<AdminUserRecord | null>(null);
    const [dailyUsd, setDailyUsd] = useState('');
    const [monthlyUsd, setMonthlyUsd] = useState('');
    const [limitsError, setLimitsError] = useState('');
    const [limitsBusy, setLimitsBusy] = useState(false);

    const loadUsers = useCallback(async () => {
        setLoading(true);
        try {
            const res = await adminApi.users();
            setUsers(res.data);
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        } finally {
            setLoading(false);
        }
    }, [showToast]);

    useEffect(() => {
        void loadUsers();
    }, [loadUsers]);

    const filteredUsers = useMemo(() => {
        const q = search.trim().toLowerCase();
        return users.filter((u) => {
            if (statusFilter !== 'all' && u.status !== statusFilter) {
                return false;
            }
            if (q) {
                const hay = [String(u.id), u.name, u.username, u.email, u.mobile, u.default_currency]
                    .join(' ')
                    .toLowerCase();
                if (!hay.includes(q)) {
                    return false;
                }
            }
            return true;
        });
    }, [users, search, statusFilter]);

    const handleFreeze = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!freezeTarget || !freezeReason.trim()) {
            return;
        }
        setFreezeBusy(true);
        try {
            await adminApi.freezeUser(freezeTarget.id, freezeReason.trim());
            showToast(`User @${freezeTarget.username} frozen.`);
            setFreezeTarget(null);
            setFreezeReason('');
            await loadUsers();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to freeze user.', 'error');
        } finally {
            setFreezeBusy(false);
        }
    };

    const handleUnfreeze = async (u: AdminUserRecord) => {
        try {
            await adminApi.unfreezeUser(u.id);
            showToast(`User @${u.username} unfrozen.`);
            await loadUsers();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to unfreeze user.', 'error');
        }
    };

    const openLimitsModal = (u: AdminUserRecord) => {
        setLimitsTarget(u);
        setDailyUsd(u.custom_daily_limit_minor !== null ? String(minorToMajor(u.custom_daily_limit_minor, 2)) : '');
        setMonthlyUsd(
            u.custom_monthly_limit_minor !== null ? String(minorToMajor(u.custom_monthly_limit_minor, 2)) : '',
        );
        setLimitsError('');
    };

    const handleSaveLimits = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!limitsTarget) {
            return;
        }
        setLimitsError('');

        let dailyMinor: number | null = null;
        let monthlyMinor: number | null = null;

        if (dailyUsd.trim()) {
            const parsed = parseToMinor(dailyUsd, 2);
            if (parsed === null) {
                setLimitsError('Daily limit must be a positive USD number (or leave blank for global default).');
                return;
            }
            dailyMinor = parsed;
        }
        if (monthlyUsd.trim()) {
            const parsed = parseToMinor(monthlyUsd, 2);
            if (parsed === null) {
                setLimitsError('Monthly limit must be a positive USD number (or leave blank for global default).');
                return;
            }
            monthlyMinor = parsed;
        }

        setLimitsBusy(true);
        try {
            await adminApi.updateUserLimits(limitsTarget.id, {
                custom_daily_limit_minor: dailyMinor,
                custom_monthly_limit_minor: monthlyMinor,
            });
            showToast(`Updated limits for @${limitsTarget.username}.`);
            setLimitsTarget(null);
            await loadUsers();
        } catch (err) {
            setLimitsError(err instanceof ApiError ? err.message : 'Unable to update limits.');
        } finally {
            setLimitsBusy(false);
        }
    };

    return (
        <>
            <header className="topbar" style={{ marginBottom: 4 }}>
                <div className="topbar-text">
                    <h1>Users & Account Controls</h1>
                    <p className="sub">
                        Inspect registered wallets, freeze/unfreeze accounts, and override USD limits.
                    </p>
                </div>
                <div className="topbar-actions">
                    <div className="searchbox">
                        <Icon name="search" />
                        <input
                            type="search"
                            placeholder="Search name, @username, email…"
                            value={search}
                            onChange={(e) => setSearch(e.target.value)}
                        />
                    </div>
                    <button
                        type="button"
                        className="btn-ghost btn-sm"
                        disabled={loading}
                        onClick={() => void loadUsers()}
                    >
                        <Icon name="refresh" />
                        <span>Refresh</span>
                    </button>
                </div>
            </header>

            <section className="panel">
                <div className="panel-head">
                    <div className="filters">
                        {(['all', 'active', 'frozen', 'deactivated'] as const).map((s) => (
                            <button
                                key={s}
                                type="button"
                                className="filter-btn"
                                aria-pressed={statusFilter === s}
                                onClick={() => setStatusFilter(s)}
                            >
                                {s.charAt(0).toUpperCase() + s.slice(1)}
                            </button>
                        ))}
                    </div>
                    <span className="hint">{filteredUsers.length} users</span>
                </div>

                {filteredUsers.length === 0 ? (
                    <p className="tx-empty">No users match the current filter.</p>
                ) : (
                    <div className="dw-table-wrap">
                        <table className="dw-table">
                            <thead>
                                <tr>
                                    <th>User</th>
                                    <th>Contact</th>
                                    <th>Currency</th>
                                    <th>Custom Limits (USD)</th>
                                    <th>Status</th>
                                    <th>Joined</th>
                                    <th>Actions</th>
                                </tr>
                            </thead>
                            <tbody>
                                {filteredUsers.map((u) => (
                                    <tr key={u.id}>
                                        <td>
                                            <strong>{u.name}</strong>{' '}
                                            {u.is_super_admin && <span className="dw-pill">Super Admin</span>}
                                            <div style={{ fontSize: '0.78rem', color: 'var(--muted)' }} dir="ltr">
                                                #{u.id} · @{u.username}
                                            </div>
                                        </td>
                                        <td>
                                            <div style={{ fontSize: '0.84rem' }}>{u.email}</div>
                                            <small style={{ color: 'var(--muted)' }} dir="ltr">
                                                {u.mobile} · {u.email_verified_at ? 'Verified' : 'Unverified'}
                                            </small>
                                        </td>
                                        <td>{u.default_currency}</td>
                                        <td style={{ fontSize: '0.8rem' }}>
                                            <div>
                                                Daily:{' '}
                                                {u.custom_daily_limit_minor !== null
                                                    ? formatMinor(
                                                          u.custom_daily_limit_minor,
                                                          'USD',
                                                          lang,
                                                          currenciesMap,
                                                      )
                                                    : 'Default'}
                                            </div>
                                            <div>
                                                Monthly:{' '}
                                                {u.custom_monthly_limit_minor !== null
                                                    ? formatMinor(
                                                          u.custom_monthly_limit_minor,
                                                          'USD',
                                                          lang,
                                                          currenciesMap,
                                                      )
                                                    : 'Default'}
                                            </div>
                                        </td>
                                        <td>
                                            <span
                                                className={`dw-badge ${
                                                    u.status === 'active' ? 'dw-badge--success' : 'dw-badge--danger'
                                                }`}
                                            >
                                                {u.status}
                                            </span>
                                            {u.frozen_reason && (
                                                <div style={{ fontSize: '0.74rem', color: 'var(--danger)' }}>
                                                    {u.frozen_reason}
                                                </div>
                                            )}
                                        </td>
                                        <td style={{ fontSize: '0.8rem', color: 'var(--muted)' }}>
                                            {formatDate(u.created_at, lang)}
                                        </td>
                                        <td>
                                            <div className="btn-row">
                                                {hasPermission('settings.manage') && (
                                                    <button
                                                        type="button"
                                                        className="btn-ghost btn-sm"
                                                        onClick={() => openLimitsModal(u)}
                                                    >
                                                        Limits
                                                    </button>
                                                )}
                                                {hasPermission('users.freeze') &&
                                                    !u.is_super_admin &&
                                                    (u.status === 'active' ? (
                                                        <button
                                                            type="button"
                                                            className="btn-danger btn-sm"
                                                            style={{ width: 'auto' }}
                                                            onClick={() => {
                                                                setFreezeTarget(u);
                                                                setFreezeReason('');
                                                            }}
                                                        >
                                                            Freeze
                                                        </button>
                                                    ) : u.status === 'frozen' ? (
                                                        <button
                                                            type="button"
                                                            className="btn-primary btn-sm"
                                                            onClick={() => void handleUnfreeze(u)}
                                                        >
                                                            Unfreeze
                                                        </button>
                                                    ) : null)}
                                            </div>
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}
            </section>

            {/* Freeze User Modal */}
            <Modal
                open={Boolean(freezeTarget)}
                onClose={() => setFreezeTarget(null)}
                title={`Freeze @${freezeTarget?.username ?? ''}`}
            >
                <form onSubmit={(e) => void handleFreeze(e)} noValidate>
                    <div className="field">
                        <label htmlFor="freezeReasonInput">Freeze reason</label>
                        <input
                            id="freezeReasonInput"
                            type="text"
                            placeholder="e.g. Verification documents required"
                            value={freezeReason}
                            onChange={(e) => setFreezeReason(e.target.value)}
                        />
                    </div>
                    <button type="submit" className="btn-danger" disabled={freezeBusy || !freezeReason.trim()}>
                        Confirm Freeze
                    </button>
                </form>
            </Modal>

            {/* Custom Limits Modal */}
            <Modal
                open={Boolean(limitsTarget)}
                onClose={() => setLimitsTarget(null)}
                title={`Custom Limits — @${limitsTarget?.username ?? ''}`}
            >
                <form onSubmit={(e) => void handleSaveLimits(e)} noValidate>
                    {limitsError && (
                        <p className="form-error" role="alert">
                            {limitsError}
                        </p>
                    )}
                    <p style={{ color: 'var(--muted)', fontSize: '0.84rem', marginBottom: 14 }}>
                        Leave blank to fall back to global platform limits.
                    </p>
                    <div className="form-grid2">
                        <div className="field">
                            <label htmlFor="userDailyLimit">Custom daily limit (USD)</label>
                            <div className="amount-wrap">
                                <input
                                    id="userDailyLimit"
                                    type="text"
                                    inputMode="decimal"
                                    placeholder="Global default"
                                    value={dailyUsd}
                                    onChange={(e) => setDailyUsd(e.target.value)}
                                />
                                <span className="cur">USD</span>
                            </div>
                        </div>
                        <div className="field">
                            <label htmlFor="userMonthlyLimit">Custom monthly limit (USD)</label>
                            <div className="amount-wrap">
                                <input
                                    id="userMonthlyLimit"
                                    type="text"
                                    inputMode="decimal"
                                    placeholder="Global default"
                                    value={monthlyUsd}
                                    onChange={(e) => setMonthlyUsd(e.target.value)}
                                />
                                <span className="cur">USD</span>
                            </div>
                        </div>
                    </div>
                    <button type="submit" className="btn-primary" disabled={limitsBusy}>
                        Save Limits
                    </button>
                </form>
            </Modal>
        </>
    );
}
