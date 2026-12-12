import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { useAuth, usePreferences, useToast } from '../../context/AppProviders';
import { adminApi, ApiError } from '../../lib/api';
import { formatDateTime, formatMinor } from '../../lib/format';
import type { BankDeposit, WithdrawalRequest } from '../../types/wallet';
import { Icon } from '../Icons';
import { Modal } from '../Modal';

interface AdminTransactionsSectionProps {
    mode: 'deposits' | 'withdrawals';
    onChanged: () => void;
}

function statusBadge(status: string): string {
    if (status === 'approved' || status === 'completed') {
        return 'dw-badge dw-badge--success';
    }
    if (status === 'rejected' || status === 'cancelled') {
        return 'dw-badge dw-badge--danger';
    }
    return 'dw-badge dw-badge--warn';
}

export function AdminTransactionsSection({ mode, onChanged }: AdminTransactionsSectionProps) {
    const { currenciesMap } = useAuth();
    const { lang } = usePreferences();
    const { showToast } = useToast();

    const [deposits, setDeposits] = useState<BankDeposit[]>([]);
    const [withdrawals, setWithdrawals] = useState<WithdrawalRequest[]>([]);
    const [statusFilter, setStatusFilter] = useState('pending');
    const [search, setSearch] = useState('');
    const [loading, setLoading] = useState(false);

    // Receipt preview modal
    const [previewDeposit, setPreviewDeposit] = useState<BankDeposit | null>(null);
    const [previewUrl, setPreviewUrl] = useState<string | null>(null);
    const [previewType, setPreviewType] = useState<string>('');
    const [previewLoading, setPreviewLoading] = useState(false);

    // Reason / reference prompt modal
    const [actionModal, setActionModal] = useState<{
        title: string;
        label: string;
        placeholder: string;
        submitLabel: string;
        danger?: boolean;
        onSubmit: (value: string) => Promise<void>;
    } | null>(null);
    const [actionValue, setActionValue] = useState('');
    const [actionBusy, setActionBusy] = useState(false);

    useEffect(() => {
        setStatusFilter('pending');
        setSearch('');
    }, [mode]);

    useEffect(() => {
        return () => {
            if (previewUrl) {
                URL.revokeObjectURL(previewUrl);
            }
        };
    }, [previewUrl]);

    const loadData = useCallback(async () => {
        setLoading(true);
        try {
            if (mode === 'deposits') {
                const res = await adminApi.deposits(statusFilter || undefined);
                setDeposits(res.data);
            } else {
                const res = await adminApi.withdrawals(statusFilter || undefined);
                setWithdrawals(res.data);
            }
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        } finally {
            setLoading(false);
        }
    }, [mode, statusFilter, showToast]);

    useEffect(() => {
        void loadData();
    }, [loadData]);

    const openReceiptPreview = async (deposit: BankDeposit) => {
        if (previewUrl) {
            URL.revokeObjectURL(previewUrl);
            setPreviewUrl(null);
        }
        setPreviewDeposit(deposit);
        setPreviewLoading(true);
        try {
            const { blob, contentType } = await adminApi.fetchDepositReceiptBlob(deposit.id);
            setPreviewType(contentType || deposit.receipt_mime);
            setPreviewUrl(URL.createObjectURL(blob));
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to preview receipt.', 'error');
            setPreviewDeposit(null);
        } finally {
            setPreviewLoading(false);
        }
    };

    const closePreview = () => {
        if (previewUrl) {
            URL.revokeObjectURL(previewUrl);
        }
        setPreviewUrl(null);
        setPreviewDeposit(null);
    };

    const handleApproveDeposit = async (id: number) => {
        try {
            await adminApi.approveDeposit(id);
            showToast(`Deposit #${id} approved and credited.`);
            closePreview();
            await loadData();
            onChanged();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to approve deposit.', 'error');
        }
    };

    const openRejectDeposit = (id: number) => {
        setActionValue('');
        setActionModal({
            title: `Reject Deposit #${id}`,
            label: 'Rejection reason',
            placeholder: 'e.g. Receipt amount does not match request',
            submitLabel: 'Reject Deposit',
            danger: true,
            onSubmit: async (reason) => {
                await adminApi.rejectDeposit(id, reason);
                showToast(`Deposit #${id} rejected.`);
                closePreview();
                await loadData();
                onChanged();
            },
        });
    };

    const openCompleteWithdrawal = (id: number) => {
        setActionValue('');
        setActionModal({
            title: `Complete Withdrawal #${id}`,
            label: 'Bank payout reference',
            placeholder: 'e.g. WIRE-2026-99102',
            submitLabel: 'Mark Completed',
            onSubmit: async (bankRef) => {
                await adminApi.completeWithdrawal(id, bankRef);
                showToast(`Withdrawal #${id} settled.`);
                await loadData();
                onChanged();
            },
        });
    };

    const openRejectWithdrawal = (id: number) => {
        setActionValue('');
        setActionModal({
            title: `Reject Withdrawal #${id}`,
            label: 'Rejection reason',
            placeholder: 'e.g. Invalid IBAN / name mismatch',
            submitLabel: 'Reject & Release Hold',
            danger: true,
            onSubmit: async (reason) => {
                await adminApi.rejectWithdrawal(id, reason);
                showToast(`Withdrawal #${id} rejected and funds released.`);
                await loadData();
                onChanged();
            },
        });
    };

    const filteredDeposits = useMemo(() => {
        const q = search.trim().toLowerCase();
        if (!q) {
            return deposits;
        }
        return deposits.filter((d) =>
            [
                String(d.id),
                String(d.user_id),
                d.transfer_reference,
                d.sender_bank_name,
                d.sender_account_name,
                d.currency,
            ]
                .join(' ')
                .toLowerCase()
                .includes(q),
        );
    }, [deposits, search]);

    const filteredWithdrawals = useMemo(() => {
        const q = search.trim().toLowerCase();
        if (!q) {
            return withdrawals;
        }
        return withdrawals.filter((w) =>
            [
                String(w.id),
                String(w.user_id),
                w.bank_name,
                w.account_holder_name,
                w.account_number,
                w.currency,
                w.bank_reference ?? '',
            ]
                .join(' ')
                .toLowerCase()
                .includes(q),
        );
    }, [withdrawals, search]);

    const handleActionModalSubmit = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!actionModal || !actionValue.trim()) {
            return;
        }
        setActionBusy(true);
        try {
            await actionModal.onSubmit(actionValue.trim());
            setActionModal(null);
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Action failed.', 'error');
        } finally {
            setActionBusy(false);
        }
    };

    return (
        <>
            <header className="topbar" style={{ marginBottom: 4 }}>
                <div className="topbar-text">
                    <h1>{mode === 'deposits' ? 'Deposit Approvals' : 'Withdrawal Approvals'}</h1>
                    <p className="sub">
                        {mode === 'deposits'
                            ? 'Inspect uploaded payment proofs and approve or reject incoming bank deposits.'
                            : 'Verify bank payout instructions, record settlement references, or reject and release holds.'}
                    </p>
                </div>
                <div className="topbar-actions">
                    <div className="searchbox">
                        <Icon name="search" />
                        <input
                            type="search"
                            placeholder="Search ID, user, ref…"
                            value={search}
                            onChange={(e) => setSearch(e.target.value)}
                        />
                    </div>
                    <button
                        type="button"
                        className="btn-ghost btn-sm"
                        disabled={loading}
                        onClick={() => void loadData()}
                    >
                        <Icon name="refresh" />
                        <span>Refresh</span>
                    </button>
                </div>
            </header>

            <section className="panel">
                <div className="panel-head">
                    <div className="filters">
                        {(mode === 'deposits'
                            ? ['pending', 'approved', 'rejected', '']
                            : ['pending', 'completed', 'rejected', 'cancelled', '']
                        ).map((s) => (
                            <button
                                key={s || 'all'}
                                type="button"
                                className="filter-btn"
                                aria-pressed={statusFilter === s}
                                onClick={() => setStatusFilter(s)}
                            >
                                {s ? s.charAt(0).toUpperCase() + s.slice(1) : 'All'}
                            </button>
                        ))}
                    </div>
                </div>

                {mode === 'deposits' ? (
                    filteredDeposits.length === 0 ? (
                        <p className="tx-empty">No deposits match this filter.</p>
                    ) : (
                        <div className="dw-table-wrap">
                            <table className="dw-table">
                                <thead>
                                    <tr>
                                        <th>ID</th>
                                        <th>User</th>
                                        <th>Amount</th>
                                        <th>Reference & Sender</th>
                                        <th>Created</th>
                                        <th>Status</th>
                                        <th>Actions</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {filteredDeposits.map((d) => (
                                        <tr key={d.id}>
                                            <td>#{d.id}</td>
                                            <td>User #{d.user_id}</td>
                                            <td>
                                                <strong>
                                                    {formatMinor(d.amount_minor, d.currency, lang, currenciesMap)}
                                                </strong>
                                            </td>
                                            <td>
                                                <div>{d.transfer_reference}</div>
                                                <small style={{ color: 'var(--muted)' }}>
                                                    {d.sender_bank_name} · {d.sender_account_name}
                                                </small>
                                            </td>
                                            <td style={{ fontSize: '0.8rem', color: 'var(--muted)' }}>
                                                {formatDateTime(d.created_at, lang)}
                                            </td>
                                            <td>
                                                <span className={statusBadge(d.status)}>{d.status}</span>
                                                {d.rejection_reason && (
                                                    <div style={{ fontSize: '0.74rem', color: 'var(--danger)' }}>
                                                        {d.rejection_reason}
                                                    </div>
                                                )}
                                            </td>
                                            <td>
                                                <div className="btn-row">
                                                    <button
                                                        type="button"
                                                        className="btn-ghost btn-sm"
                                                        onClick={() => void openReceiptPreview(d)}
                                                    >
                                                        <Icon name="eye" />
                                                        <span>Preview</span>
                                                    </button>
                                                    <button
                                                        type="button"
                                                        className="btn-ghost btn-sm"
                                                        aria-label="Download receipt"
                                                        onClick={() => void adminApi.downloadDepositReceipt(d.id)}
                                                    >
                                                        <Icon name="download" />
                                                    </button>
                                                    {d.status === 'pending' && (
                                                        <>
                                                            <button
                                                                type="button"
                                                                className="btn-primary btn-sm"
                                                                onClick={() => void handleApproveDeposit(d.id)}
                                                            >
                                                                Approve
                                                            </button>
                                                            <button
                                                                type="button"
                                                                className="btn-danger btn-sm"
                                                                style={{ width: 'auto' }}
                                                                onClick={() => openRejectDeposit(d.id)}
                                                            >
                                                                Reject
                                                            </button>
                                                        </>
                                                    )}
                                                </div>
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        </div>
                    )
                ) : filteredWithdrawals.length === 0 ? (
                    <p className="tx-empty">No withdrawals match this filter.</p>
                ) : (
                    <div className="dw-table-wrap">
                        <table className="dw-table">
                            <thead>
                                <tr>
                                    <th>ID</th>
                                    <th>User</th>
                                    <th>Payout / Fee</th>
                                    <th>Destination Bank</th>
                                    <th>Created</th>
                                    <th>Status</th>
                                    <th>Actions</th>
                                </tr>
                            </thead>
                            <tbody>
                                {filteredWithdrawals.map((w) => (
                                    <tr key={w.id}>
                                        <td>#{w.id}</td>
                                        <td>User #{w.user_id}</td>
                                        <td>
                                            <strong>
                                                {formatMinor(w.amount_minor, w.currency, lang, currenciesMap)}
                                            </strong>
                                            <div style={{ fontSize: '0.75rem', color: 'var(--muted)' }}>
                                                Fee: {formatMinor(w.fee_minor, w.currency, lang, currenciesMap)} · Hold:{' '}
                                                {formatMinor(w.total_hold_minor, w.currency, lang, currenciesMap)}
                                            </div>
                                        </td>
                                        <td>
                                            <div>
                                                <strong>{w.bank_name}</strong> · {w.account_holder_name}
                                            </div>
                                            <small style={{ color: 'var(--muted)' }} dir="ltr">
                                                #{w.account_number}
                                                {w.iban ? ` · IBAN: ${w.iban}` : ''}
                                            </small>
                                        </td>
                                        <td style={{ fontSize: '0.8rem', color: 'var(--muted)' }}>
                                            {formatDateTime(w.created_at, lang)}
                                        </td>
                                        <td>
                                            <span className={statusBadge(w.status)}>{w.status}</span>
                                            {w.bank_reference && (
                                                <div style={{ fontSize: '0.74rem', color: 'var(--muted)' }}>
                                                    Ref: {w.bank_reference}
                                                </div>
                                            )}
                                            {w.rejection_reason && (
                                                <div style={{ fontSize: '0.74rem', color: 'var(--danger)' }}>
                                                    {w.rejection_reason}
                                                </div>
                                            )}
                                        </td>
                                        <td>
                                            {w.status === 'pending' && (
                                                <div className="btn-row">
                                                    <button
                                                        type="button"
                                                        className="btn-primary btn-sm"
                                                        onClick={() => openCompleteWithdrawal(w.id)}
                                                    >
                                                        Complete
                                                    </button>
                                                    <button
                                                        type="button"
                                                        className="btn-danger btn-sm"
                                                        style={{ width: 'auto' }}
                                                        onClick={() => openRejectWithdrawal(w.id)}
                                                    >
                                                        Reject
                                                    </button>
                                                </div>
                                            )}
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}
            </section>

            {/* Receipt Preview Modal */}
            <Modal
                open={Boolean(previewDeposit)}
                onClose={closePreview}
                title={`Deposit #${previewDeposit?.id ?? ''} Receipt`}
            >
                {previewDeposit && (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
                        <div className="quote-box" style={{ marginBottom: 0 }}>
                            <div className="sum-row" style={{ padding: '4px 0', borderTop: 0 }}>
                                <span className="lab">Amount</span>
                                <span className="val">
                                    {formatMinor(
                                        previewDeposit.amount_minor,
                                        previewDeposit.currency,
                                        lang,
                                        currenciesMap,
                                    )}
                                </span>
                            </div>
                            <div className="sum-row" style={{ padding: '4px 0' }}>
                                <span className="lab">User ID</span>
                                <span className="val">#{previewDeposit.user_id}</span>
                            </div>
                            <div className="sum-row" style={{ padding: '4px 0' }}>
                                <span className="lab">Reference</span>
                                <span className="val">{previewDeposit.transfer_reference}</span>
                            </div>
                            <div className="sum-row" style={{ padding: '4px 0' }}>
                                <span className="lab">MIME / Size</span>
                                <span className="val">
                                    {previewDeposit.receipt_mime} (
                                    {Math.round(previewDeposit.receipt_size_bytes / 1024)} KB)
                                </span>
                            </div>
                        </div>

                        {previewLoading ? (
                            <div className="center" style={{ padding: 24 }}>
                                <span className="spinner lg" />
                            </div>
                        ) : previewUrl && previewType.startsWith('image/') ? (
                            <img
                                src={previewUrl}
                                alt={`Receipt for deposit #${previewDeposit.id}`}
                                className="admin-receipt-img"
                            />
                        ) : previewUrl && previewType.includes('pdf') ? (
                            <iframe
                                src={previewUrl}
                                title={`Receipt PDF #${previewDeposit.id}`}
                                style={{
                                    width: '100%',
                                    height: 420,
                                    borderRadius: 'var(--radius-sm)',
                                    border: '1px solid var(--line)',
                                }}
                            />
                        ) : (
                            <p className="tx-empty">Preview unavailable — download the file to inspect.</p>
                        )}

                        <div className="btn-row">
                            <button
                                type="button"
                                className="btn-ghost btn-sm"
                                onClick={() => void adminApi.downloadDepositReceipt(previewDeposit.id)}
                            >
                                <Icon name="download" />
                                <span>Download</span>
                            </button>
                            {previewDeposit.status === 'pending' && (
                                <>
                                    <button
                                        type="button"
                                        className="btn-primary btn-sm"
                                        style={{ marginInlineStart: 'auto' }}
                                        onClick={() => void handleApproveDeposit(previewDeposit.id)}
                                    >
                                        Approve Deposit
                                    </button>
                                    <button
                                        type="button"
                                        className="btn-danger btn-sm"
                                        style={{ width: 'auto' }}
                                        onClick={() => openRejectDeposit(previewDeposit.id)}
                                    >
                                        Reject
                                    </button>
                                </>
                            )}
                        </div>
                    </div>
                )}
            </Modal>

            {/* Action Input Modal */}
            <Modal open={Boolean(actionModal)} onClose={() => setActionModal(null)} title={actionModal?.title ?? ''}>
                {actionModal && (
                    <form onSubmit={(e) => void handleActionModalSubmit(e)} noValidate>
                        <div className="field">
                            <label htmlFor="adminActionVal">{actionModal.label}</label>
                            <input
                                id="adminActionVal"
                                type="text"
                                placeholder={actionModal.placeholder}
                                value={actionValue}
                                onChange={(e) => setActionValue(e.target.value)}
                            />
                        </div>
                        <button
                            type="submit"
                            className={actionModal.danger ? 'btn-danger' : 'btn-primary'}
                            disabled={actionBusy || !actionValue.trim()}
                        >
                            {actionModal.submitLabel}
                        </button>
                    </form>
                )}
            </Modal>
        </>
    );
}
