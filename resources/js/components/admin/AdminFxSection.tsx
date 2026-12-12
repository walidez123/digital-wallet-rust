import React, { useCallback, useEffect, useState } from 'react';
import { usePreferences, useToast } from '../../context/AppProviders';
import { adminApi, ApiError } from '../../lib/api';
import { formatDateTime } from '../../lib/format';
import type { Currency, ExchangeRate, ExchangeRateRevision } from '../../types/wallet';
import { Icon } from '../Icons';
import { Modal } from '../Modal';

export function AdminFxSection() {
    const { lang } = usePreferences();
    const { showToast } = useToast();

    const [currencies, setCurrencies] = useState<Currency[]>([]);
    const [rates, setRates] = useState<ExchangeRate[]>([]);
    const [revisions, setRevisions] = useState<ExchangeRateRevision[]>([]);

    // Add currency modal
    const [addCurOpen, setAddCurOpen] = useState(false);
    const [newCode, setNewCode] = useState('');
    const [newName, setNewName] = useState('');
    const [newSymbol, setNewSymbol] = useState('');
    const [newDigits, setNewDigits] = useState('2');

    // Edit currency modal
    const [editCur, setEditCur] = useState<Currency | null>(null);
    const [editName, setEditName] = useState('');
    const [editSymbol, setEditSymbol] = useState('');
    const [editActive, setEditActive] = useState(true);

    // Upsert FX rate form
    const [fxBase, setFxBase] = useState('USD');
    const [fxQuote, setFxQuote] = useState('EGP');
    const [fxRate, setFxRate] = useState('');
    const [fxSpread, setFxSpread] = useState('50');
    const [fxReason, setFxReason] = useState('');

    const loadAll = useCallback(async () => {
        try {
            const [cRes, rRes, revRes] = await Promise.all([
                adminApi.currencies(),
                adminApi.exchangeRates(),
                adminApi.exchangeRateRevisions(),
            ]);
            setCurrencies(cRes.currencies);
            setRates(rRes.exchange_rates);
            setRevisions(revRes.data);
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        }
    }, [showToast]);

    useEffect(() => {
        void loadAll();
    }, [loadAll]);

    const handleCreateCurrency = async (e: React.FormEvent) => {
        e.preventDefault();
        try {
            await adminApi.createCurrency({
                code: newCode.trim().toUpperCase(),
                name: newName.trim(),
                symbol: newSymbol.trim(),
                minor_unit_digits: Number.parseInt(newDigits, 10) || 2,
                is_active: true,
            });
            showToast(`Currency ${newCode.toUpperCase()} added.`);
            setAddCurOpen(false);
            setNewCode('');
            setNewName('');
            setNewSymbol('');
            await loadAll();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to create currency.', 'error');
        }
    };

    const handleUpdateCurrency = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!editCur) {
            return;
        }
        try {
            await adminApi.updateCurrency(editCur.code, {
                name: editName.trim(),
                symbol: editSymbol.trim(),
                is_active: editActive,
            });
            showToast(`Currency ${editCur.code} updated.`);
            setEditCur(null);
            await loadAll();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to update currency.', 'error');
        }
    };

    const handleUpsertRate = async (e: React.FormEvent) => {
        e.preventDefault();
        try {
            await adminApi.upsertExchangeRate({
                base_currency: fxBase,
                quote_currency: fxQuote,
                rate: fxRate.trim(),
                spread_bps: Number.parseInt(fxSpread, 10) || 0,
                is_active: true,
                reason: fxReason.trim() || undefined,
            });
            showToast(`Exchange rate ${fxBase}/${fxQuote} saved.`);
            setFxRate('');
            setFxReason('');
            await loadAll();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to save exchange rate.', 'error');
        }
    };

    return (
        <>
            <header className="topbar" style={{ marginBottom: 4 }}>
                <div className="topbar-text">
                    <h1>Currencies & Exchange Rates</h1>
                    <p className="sub">
                        Add supported currencies, toggle active status, and publish live FX rates with spreads.
                    </p>
                </div>
                <button type="button" className="btn-ghost btn-sm" onClick={() => void loadAll()}>
                    <Icon name="refresh" />
                    <span>Refresh</span>
                </button>
            </header>

            <div className="layout-equal">
                {/* Currencies */}
                <section className="panel">
                    <div className="panel-head">
                        <h2>Currencies</h2>
                        <button
                            type="button"
                            className="btn-primary btn-sm"
                            style={{ marginInlineStart: 'auto' }}
                            onClick={() => setAddCurOpen(true)}
                        >
                            <Icon name="plus" />
                            <span>Add Currency</span>
                        </button>
                    </div>
                    <div className="dw-table-wrap">
                        <table className="dw-table">
                            <thead>
                                <tr>
                                    <th>Code</th>
                                    <th>Name</th>
                                    <th>Symbol</th>
                                    <th>Digits</th>
                                    <th>Status</th>
                                    <th>Actions</th>
                                </tr>
                            </thead>
                            <tbody>
                                {currencies.map((c) => (
                                    <tr key={c.code}>
                                        <td>
                                            <strong>{c.code}</strong>{' '}
                                            {c.is_base && <span className="dw-pill">Base</span>}
                                        </td>
                                        <td>{c.name}</td>
                                        <td>{c.symbol}</td>
                                        <td>{c.minor_unit_digits}</td>
                                        <td>
                                            <span
                                                className={`dw-badge ${
                                                    c.is_active ? 'dw-badge--success' : 'dw-badge--danger'
                                                }`}
                                            >
                                                {c.is_active ? 'Active' : 'Inactive'}
                                            </span>
                                        </td>
                                        <td>
                                            <button
                                                type="button"
                                                className="btn-ghost btn-sm"
                                                onClick={() => {
                                                    setEditCur(c);
                                                    setEditName(c.name);
                                                    setEditSymbol(c.symbol);
                                                    setEditActive(c.is_active);
                                                }}
                                            >
                                                Edit
                                            </button>
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                </section>

                {/* Exchange Rates */}
                <section className="panel">
                    <div className="panel-head">
                        <h2>Exchange Rates</h2>
                    </div>
                    {rates.map((r) => (
                        <div className="sum-row" key={r.id}>
                            <span className="lab">
                                {r.base_currency} → {r.quote_currency} ({r.spread_bps} bps spread)
                            </span>
                            <span className="val" dir="ltr">
                                {r.rate}
                            </span>
                        </div>
                    ))}

                    <form onSubmit={(e) => void handleUpsertRate(e)} style={{ marginTop: 18 }}>
                        <div className="form-grid2">
                            <div className="field">
                                <label htmlFor="admFxBase">Base</label>
                                <select id="admFxBase" value={fxBase} onChange={(e) => setFxBase(e.target.value)}>
                                    {currencies.map((c) => (
                                        <option key={c.code} value={c.code}>
                                            {c.code}
                                        </option>
                                    ))}
                                </select>
                            </div>
                            <div className="field">
                                <label htmlFor="admFxQuote">Quote</label>
                                <select id="admFxQuote" value={fxQuote} onChange={(e) => setFxQuote(e.target.value)}>
                                    {currencies.map((c) => (
                                        <option key={c.code} value={c.code}>
                                            {c.code}
                                        </option>
                                    ))}
                                </select>
                            </div>
                            <div className="field">
                                <label htmlFor="admFxRate">Rate</label>
                                <input
                                    id="admFxRate"
                                    type="text"
                                    placeholder="50.0000"
                                    value={fxRate}
                                    onChange={(e) => setFxRate(e.target.value)}
                                />
                            </div>
                            <div className="field">
                                <label htmlFor="admFxSpread">Spread (bps)</label>
                                <input
                                    id="admFxSpread"
                                    type="number"
                                    value={fxSpread}
                                    onChange={(e) => setFxSpread(e.target.value)}
                                />
                            </div>
                        </div>
                        <div className="field">
                            <label htmlFor="admFxReason">Reason (optional)</label>
                            <input
                                id="admFxReason"
                                type="text"
                                value={fxReason}
                                onChange={(e) => setFxReason(e.target.value)}
                            />
                        </div>
                        <button type="submit" className="btn-primary">
                            Publish FX Rate
                        </button>
                    </form>
                </section>
            </div>

            {revisions.length > 0 && (
                <section className="panel">
                    <div className="panel-head">
                        <h2>FX Rate Revision History</h2>
                    </div>
                    <div className="dw-table-wrap">
                        <table className="dw-table">
                            <thead>
                                <tr>
                                    <th>Pair</th>
                                    <th>Rate</th>
                                    <th>Spread</th>
                                    <th>Reason</th>
                                    <th>Date</th>
                                </tr>
                            </thead>
                            <tbody>
                                {revisions.slice(0, 15).map((rev) => (
                                    <tr key={rev.id}>
                                        <td>
                                            {rev.base_currency} → {rev.quote_currency}
                                        </td>
                                        <td dir="ltr">{rev.rate}</td>
                                        <td>{rev.spread_bps} bps</td>
                                        <td>{rev.reason || '—'}</td>
                                        <td style={{ fontSize: '0.8rem', color: 'var(--muted)' }}>
                                            {formatDateTime(rev.created_at, lang)}
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                </section>
            )}

            {/* Add Currency Modal */}
            <Modal open={addCurOpen} onClose={() => setAddCurOpen(false)} title="Add Currency">
                <form onSubmit={(e) => void handleCreateCurrency(e)}>
                    <div className="form-grid2">
                        <div className="field">
                            <label htmlFor="newCurCode">ISO Code (3 chars)</label>
                            <input
                                id="newCurCode"
                                type="text"
                                maxLength={3}
                                placeholder="GBP"
                                value={newCode}
                                onChange={(e) => setNewCode(e.target.value.toUpperCase())}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="newCurSym">Symbol</label>
                            <input
                                id="newCurSym"
                                type="text"
                                maxLength={8}
                                placeholder="£"
                                value={newSymbol}
                                onChange={(e) => setNewSymbol(e.target.value)}
                            />
                        </div>
                    </div>
                    <div className="form-grid2">
                        <div className="field">
                            <label htmlFor="newCurName">Name</label>
                            <input
                                id="newCurName"
                                type="text"
                                placeholder="British Pound"
                                value={newName}
                                onChange={(e) => setNewName(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="newCurDigits">Minor unit digits</label>
                            <input
                                id="newCurDigits"
                                type="number"
                                value={newDigits}
                                onChange={(e) => setNewDigits(e.target.value)}
                            />
                        </div>
                    </div>
                    <button type="submit" className="btn-primary">
                        Create Currency
                    </button>
                </form>
            </Modal>

            {/* Edit Currency Modal */}
            <Modal open={Boolean(editCur)} onClose={() => setEditCur(null)} title={`Edit ${editCur?.code ?? ''}`}>
                <form onSubmit={(e) => void handleUpdateCurrency(e)}>
                    <div className="field">
                        <label htmlFor="editCurName">Name</label>
                        <input
                            id="editCurName"
                            type="text"
                            value={editName}
                            onChange={(e) => setEditName(e.target.value)}
                        />
                    </div>
                    <div className="field">
                        <label htmlFor="editCurSym">Symbol</label>
                        <input
                            id="editCurSym"
                            type="text"
                            value={editSymbol}
                            onChange={(e) => setEditSymbol(e.target.value)}
                        />
                    </div>
                    <div className="auth-between">
                        <label className="check-row">
                            <input
                                type="checkbox"
                                checked={editActive}
                                onChange={(e) => setEditActive(e.target.checked)}
                            />
                            <span>Active</span>
                        </label>
                    </div>
                    <button type="submit" className="btn-primary">
                        Save Currency
                    </button>
                </form>
            </Modal>
        </>
    );
}
