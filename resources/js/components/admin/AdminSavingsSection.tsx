import React, { useCallback, useEffect, useState } from 'react';
import { useAuth, usePreferences, useToast } from '../../context/AppProviders';
import { adminApi, ApiError } from '../../lib/api';
import { bpsToPercent, formatMinor, getMinorDigits, minorToMajor, parseToMinor } from '../../lib/format';
import type { Currency, PayoutFrequency, SavingsAccrualSummary, SavingsPlanView } from '../../types/wallet';
import { Icon } from '../Icons';
import { Modal } from '../Modal';

export function AdminSavingsSection() {
    const { currenciesMap } = useAuth();
    const { lang } = usePreferences();
    const { showToast } = useToast();

    const [plans, setPlans] = useState<SavingsPlanView[]>([]);
    const [currencies, setCurrencies] = useState<Currency[]>([]);
    const [accrualResult, setAccrualResult] = useState<SavingsAccrualSummary | null>(null);

    // Create plan modal
    const [createOpen, setCreateOpen] = useState(false);
    const [slug, setSlug] = useState('');
    const [name, setName] = useState('');
    const [desc, setDesc] = useState('');
    const [freq, setFreq] = useState<PayoutFrequency>('monthly');
    const [apyBps, setApyBps] = useState('600');
    const [shareBps, setShareBps] = useState('2000');
    const [minUsd, setMinUsd] = useState('50');

    // Edit plan modal
    const [editPlan, setEditPlan] = useState<SavingsPlanView | null>(null);
    const [editName, setEditName] = useState('');
    const [editDesc, setEditDesc] = useState('');
    const [editApy, setEditApy] = useState('');
    const [editShare, setEditShare] = useState('');
    const [editMinUsd, setEditMinUsd] = useState('');
    const [editActive, setEditActive] = useState(true);

    // Currency minimum modal
    const [minModalPlan, setMinModalPlan] = useState<SavingsPlanView | null>(null);
    const [minCurrency, setMinCurrency] = useState('EGP');
    const [minAmount, setMinAmount] = useState('');

    const loadAll = useCallback(async () => {
        try {
            const [pRes, cRes] = await Promise.all([
                adminApi.savingsPlans(),
                adminApi.currencies().catch(() => ({ currencies: [] as Currency[] })),
            ]);
            setPlans(pRes.plans);
            setCurrencies(cRes.currencies);
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        }
    }, [showToast]);

    useEffect(() => {
        void loadAll();
    }, [loadAll]);

    const handleCreatePlan = async (e: React.FormEvent) => {
        e.preventDefault();
        const minUsdMinor = parseToMinor(minUsd, 2) ?? 0;
        try {
            await adminApi.createSavingsPlan({
                slug: slug.trim().toLowerCase(),
                name: name.trim(),
                description: desc.trim() || undefined,
                payout_frequency: freq,
                annual_interest_rate_bps: Number.parseInt(apyBps, 10) || 0,
                admin_share_bps: Number.parseInt(shareBps, 10) || 0,
                min_balance_usd_minor: minUsdMinor,
                is_active: true,
            });
            showToast('Savings plan created.');
            setCreateOpen(false);
            setSlug('');
            setName('');
            setDesc('');
            await loadAll();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to create plan.', 'error');
        }
    };

    const openEditModal = (pv: SavingsPlanView) => {
        setEditPlan(pv);
        setEditName(pv.plan.name);
        setEditDesc(pv.plan.description ?? '');
        setEditApy(String(pv.plan.annual_interest_rate_bps));
        setEditShare(String(pv.plan.admin_share_bps));
        setEditMinUsd(String(minorToMajor(pv.plan.min_balance_usd_minor, 2)));
        setEditActive(pv.plan.is_active);
    };

    const handleSavePlan = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!editPlan) {
            return;
        }
        const minUsdMinor = parseToMinor(editMinUsd, 2) ?? 0;
        try {
            await adminApi.updateSavingsPlan(editPlan.plan.id, {
                name: editName.trim(),
                description: editDesc.trim(),
                annual_interest_rate_bps: Number.parseInt(editApy, 10) || 0,
                admin_share_bps: Number.parseInt(editShare, 10) || 0,
                min_balance_usd_minor: minUsdMinor,
                is_active: editActive,
            });
            showToast('Savings plan updated.');
            setEditPlan(null);
            await loadAll();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to update plan.', 'error');
        }
    };

    const handleUpsertMinimum = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!minModalPlan) {
            return;
        }
        const digits = getMinorDigits(minCurrency, currenciesMap);
        const minor = parseToMinor(minAmount, digits);
        if (minor === null) {
            showToast('Enter a valid positive minimum balance.', 'error');
            return;
        }
        try {
            await adminApi.upsertSavingsMinimum(minModalPlan.plan.id, minCurrency, minor);
            showToast(`Updated ${minCurrency} minimum for ${minModalPlan.plan.name}.`);
            setMinModalPlan(null);
            setMinAmount('');
            await loadAll();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to save currency minimum.', 'error');
        }
    };

    const handleTriggerAccrual = async () => {
        try {
            const res = await adminApi.triggerSavingsAccrual();
            setAccrualResult(res.accrual);
            showToast('Savings interest accrual completed.');
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to trigger accrual.', 'error');
        }
    };

    return (
        <>
            <header className="topbar" style={{ marginBottom: 4 }}>
                <div className="topbar-text">
                    <h1>Savings Plans & Yield Controls</h1>
                    <p className="sub">
                        Create plans, configure APY & currency minimums, and run due interest accruals.
                    </p>
                </div>
                <div className="topbar-actions">
                    <button type="button" className="btn-ghost btn-sm" onClick={() => setCreateOpen(true)}>
                        <Icon name="plus" />
                        <span>New Plan</span>
                    </button>
                    <button type="button" className="btn-primary btn-sm" onClick={() => void handleTriggerAccrual()}>
                        <Icon name="chart" />
                        <span>Trigger Accrual</span>
                    </button>
                </div>
            </header>

            {accrualResult && (
                <section className="panel">
                    <div className="panel-head">
                        <h2>Last Accrual Output</h2>
                        <button
                            type="button"
                            className="btn-ghost btn-sm"
                            style={{ marginInlineStart: 'auto' }}
                            onClick={() => setAccrualResult(null)}
                        >
                            Dismiss
                        </button>
                    </div>
                    <pre className="admin-json-pre">{JSON.stringify(accrualResult, null, 2)}</pre>
                </section>
            )}

            <div className="cards-grid">
                {plans.map((pv) => (
                    <article
                        className="panel"
                        key={pv.plan.id}
                        style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
                    >
                        <div className="panel-head" style={{ marginBottom: 0 }}>
                            <h3>{pv.plan.name}</h3>
                            <span
                                className={`dw-badge ${pv.plan.is_active ? 'dw-badge--success' : 'dw-badge--danger'}`}
                                style={{ marginInlineStart: 'auto' }}
                            >
                                {pv.plan.is_active ? 'Active' : 'Disabled'}
                            </span>
                        </div>
                        <small style={{ color: 'var(--muted)' }}>
                            Slug: {pv.plan.slug} · {pv.plan.payout_frequency}
                        </small>
                        {pv.plan.description && <p style={{ fontSize: '0.86rem' }}>{pv.plan.description}</p>}

                        <div className="sum-row" style={{ padding: '6px 0', borderTop: 0 }}>
                            <span className="lab">APY</span>
                            <span className="val">{bpsToPercent(pv.plan.annual_interest_rate_bps, lang)}</span>
                        </div>
                        <div className="sum-row" style={{ padding: '6px 0' }}>
                            <span className="lab">Platform Share</span>
                            <span className="val">{bpsToPercent(pv.plan.admin_share_bps, lang)}</span>
                        </div>
                        <div className="sum-row" style={{ padding: '6px 0' }}>
                            <span className="lab">Base Min (USD)</span>
                            <span className="val">
                                {formatMinor(pv.plan.min_balance_usd_minor, 'USD', lang, currenciesMap)}
                            </span>
                        </div>

                        {pv.currency_minimums.length > 0 && (
                            <div className="dw-chips">
                                {pv.currency_minimums.map((m) => (
                                    <span key={m.id} className="dw-chip">
                                        {m.currency}:{' '}
                                        {formatMinor(m.min_balance_minor, m.currency, lang, currenciesMap)}
                                    </span>
                                ))}
                            </div>
                        )}

                        <div className="btn-row" style={{ marginTop: 'auto', paddingTop: 8 }}>
                            <button type="button" className="btn-ghost btn-sm" onClick={() => openEditModal(pv)}>
                                Edit Plan
                            </button>
                            <button
                                type="button"
                                className="btn-ghost btn-sm"
                                onClick={() => {
                                    setMinModalPlan(pv);
                                    setMinAmount('');
                                }}
                            >
                                Set Currency Min
                            </button>
                        </div>
                    </article>
                ))}
            </div>

            {/* Create Plan Modal */}
            <Modal open={createOpen} onClose={() => setCreateOpen(false)} title="Create Savings Plan">
                <form onSubmit={(e) => void handleCreatePlan(e)}>
                    <div className="form-grid2">
                        <div className="field">
                            <label htmlFor="savNewSlug">Slug</label>
                            <input
                                id="savNewSlug"
                                type="text"
                                placeholder="vip-annual"
                                value={slug}
                                onChange={(e) => setSlug(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="savNewName">Name</label>
                            <input
                                id="savNewName"
                                type="text"
                                placeholder="VIP Growth"
                                value={name}
                                onChange={(e) => setName(e.target.value)}
                            />
                        </div>
                    </div>
                    <div className="field">
                        <label htmlFor="savNewDesc">Description</label>
                        <input id="savNewDesc" type="text" value={desc} onChange={(e) => setDesc(e.target.value)} />
                    </div>
                    <div className="form-grid2">
                        <div className="field">
                            <label htmlFor="savNewFreq">Payout frequency</label>
                            <select
                                id="savNewFreq"
                                value={freq}
                                onChange={(e) => setFreq(e.target.value as PayoutFrequency)}
                            >
                                <option value="daily">daily</option>
                                <option value="weekly">weekly</option>
                                <option value="monthly">monthly</option>
                            </select>
                        </div>
                        <div className="field">
                            <label htmlFor="savNewMin">Min balance (USD)</label>
                            <input
                                id="savNewMin"
                                type="text"
                                inputMode="decimal"
                                value={minUsd}
                                onChange={(e) => setMinUsd(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="savNewApy">APY (bps)</label>
                            <input
                                id="savNewApy"
                                type="number"
                                value={apyBps}
                                onChange={(e) => setApyBps(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="savNewShare">Admin share (bps)</label>
                            <input
                                id="savNewShare"
                                type="number"
                                value={shareBps}
                                onChange={(e) => setShareBps(e.target.value)}
                            />
                        </div>
                    </div>
                    <button type="submit" className="btn-primary">
                        Create Plan
                    </button>
                </form>
            </Modal>

            {/* Edit Plan Modal */}
            <Modal
                open={Boolean(editPlan)}
                onClose={() => setEditPlan(null)}
                title={`Edit Plan — ${editPlan?.plan.name ?? ''}`}
            >
                <form onSubmit={(e) => void handleSavePlan(e)}>
                    <div className="field">
                        <label htmlFor="savEditName">Name</label>
                        <input
                            id="savEditName"
                            type="text"
                            value={editName}
                            onChange={(e) => setEditName(e.target.value)}
                        />
                    </div>
                    <div className="field">
                        <label htmlFor="savEditDesc">Description</label>
                        <input
                            id="savEditDesc"
                            type="text"
                            value={editDesc}
                            onChange={(e) => setEditDesc(e.target.value)}
                        />
                    </div>
                    <div className="form-grid2">
                        <div className="field">
                            <label htmlFor="savEditApy">APY (bps)</label>
                            <input
                                id="savEditApy"
                                type="number"
                                value={editApy}
                                onChange={(e) => setEditApy(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="savEditShare">Admin share (bps)</label>
                            <input
                                id="savEditShare"
                                type="number"
                                value={editShare}
                                onChange={(e) => setEditShare(e.target.value)}
                            />
                        </div>
                    </div>
                    <div className="field">
                        <label htmlFor="savEditMin">Base min balance (USD)</label>
                        <input
                            id="savEditMin"
                            type="text"
                            inputMode="decimal"
                            value={editMinUsd}
                            onChange={(e) => setEditMinUsd(e.target.value)}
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
                        Save Plan
                    </button>
                </form>
            </Modal>

            {/* Currency Minimum Modal */}
            <Modal
                open={Boolean(minModalPlan)}
                onClose={() => setMinModalPlan(null)}
                title={`Set Currency Minimum — ${minModalPlan?.plan.name ?? ''}`}
            >
                <form onSubmit={(e) => void handleUpsertMinimum(e)}>
                    <div className="form-grid2">
                        <div className="field">
                            <label htmlFor="savMinCur">Currency</label>
                            <select id="savMinCur" value={minCurrency} onChange={(e) => setMinCurrency(e.target.value)}>
                                {(currencies.length > 0
                                    ? currencies.map((c) => c.code)
                                    : ['USD', 'EGP', 'SAR', 'AED', 'EUR']
                                ).map((code) => (
                                    <option key={code} value={code}>
                                        {code}
                                    </option>
                                ))}
                            </select>
                        </div>
                        <div className="field">
                            <label htmlFor="savMinVal">Minimum balance</label>
                            <input
                                id="savMinVal"
                                type="text"
                                inputMode="decimal"
                                placeholder="500.00"
                                value={minAmount}
                                onChange={(e) => setMinAmount(e.target.value)}
                            />
                        </div>
                    </div>
                    <button type="submit" className="btn-primary">
                        Save Minimum
                    </button>
                </form>
            </Modal>
        </>
    );
}
