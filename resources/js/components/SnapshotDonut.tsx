import { useState } from 'react';
import { useAuth, usePreferences } from '../context/AppProviders';
import { formatCompactMinor, formatPercent } from '../lib/format';

type SliceKey = 'wallet' | 'fund' | 'hold';

const CIRC = 339.29; // 2 * pi * 54

interface SnapshotDonutProps {
    walletMinor: number;
    savingsMinor: number;
    holdMinor: number;
    currency: string;
}

export function SnapshotDonut({ walletMinor, savingsMinor, holdMinor, currency }: SnapshotDonutProps) {
    const { lang, t } = usePreferences();
    const { currenciesMap } = useAuth();
    const [selected, setSelected] = useState<SliceKey | null>(null);
    const [hover, setHover] = useState<SliceKey | null>(null);

    const totalMinor = Math.max(0, walletMinor) + Math.max(0, savingsMinor) + Math.max(0, holdMinor);
    const walletShare = totalMinor > 0 ? Math.max(0, walletMinor) / totalMinor : 0;
    const fundShare = totalMinor > 0 ? Math.max(0, savingsMinor) / totalMinor : 0;
    const holdShare = totalMinor > 0 ? Math.max(0, holdMinor) / totalMinor : 0;

    const walletLen = walletShare * CIRC;
    const fundLen = fundShare * CIRC;
    const holdLen = holdShare * CIRC;

    const fundAngle = -90 + walletShare * 360;
    const holdAngle = fundAngle + fundShare * 360;

    const active = hover ?? selected;

    const slices: Array<{ key: SliceKey; label: string; amount: number; dotClass: string }> = [
        { key: 'wallet', label: t('snap.wallet'), amount: walletMinor, dotClass: 'dot-wallet' },
        { key: 'fund', label: t('snap.fund'), amount: savingsMinor, dotClass: 'dot-fund' },
    ];
    if (holdMinor > 0) {
        slices.push({ key: 'hold', label: t('snap.hold'), amount: holdMinor, dotClass: 'dot-hold' });
    }

    const activeSlice = slices.find((s) => s.key === active);
    const centerLabel = activeSlice
        ? `${activeSlice.label} · ${formatPercent(totalMinor > 0 ? activeSlice.amount / totalMinor : 0, lang)}`
        : t('snap.totalLabel');
    const centerAmount = formatCompactMinor(
        activeSlice ? activeSlice.amount : totalMinor,
        currency,
        lang,
        currenciesMap,
    );

    const toggleSlice = (key: SliceKey) => {
        setSelected((prev) => (prev === key ? null : key));
    };

    return (
        <div className="donut-wrap">
            <div className="donut" role="img" aria-label={t('snap.title')}>
                <svg viewBox="0 0 140 140" width="176" height="176">
                    <circle cx="70" cy="70" r="54" fill="none" stroke="var(--surface-2)" strokeWidth="16" />
                    <circle
                        className={`donut-seg donut-seg-wallet${active && active !== 'wallet' ? ' is-dim' : ''}${
                            active === 'wallet' ? ' is-selected' : ''
                        }`}
                        cx="70"
                        cy="70"
                        r="54"
                        fill="none"
                        strokeWidth="16"
                        strokeDasharray={`${walletLen} ${CIRC - walletLen}`}
                        transform="rotate(-90 70 70)"
                        tabIndex={0}
                        role="button"
                        aria-pressed={selected === 'wallet'}
                        aria-label={t('snap.wallet')}
                        onMouseEnter={() => setHover('wallet')}
                        onMouseLeave={() => setHover(null)}
                        onFocus={() => setHover('wallet')}
                        onBlur={() => setHover(null)}
                        onClick={() => toggleSlice('wallet')}
                        onKeyDown={(e) => {
                            if (e.key === 'Enter' || e.key === ' ') {
                                e.preventDefault();
                                toggleSlice('wallet');
                            }
                        }}
                    >
                        <title>{t('snap.wallet')}</title>
                    </circle>
                    <circle
                        className={`donut-seg donut-seg-fund${active && active !== 'fund' ? ' is-dim' : ''}${
                            active === 'fund' ? ' is-selected' : ''
                        }`}
                        cx="70"
                        cy="70"
                        r="54"
                        fill="none"
                        strokeWidth="16"
                        strokeDasharray={`${fundLen} ${CIRC - fundLen}`}
                        transform={`rotate(${fundAngle} 70 70)`}
                        tabIndex={0}
                        role="button"
                        aria-pressed={selected === 'fund'}
                        aria-label={t('snap.fund')}
                        onMouseEnter={() => setHover('fund')}
                        onMouseLeave={() => setHover(null)}
                        onFocus={() => setHover('fund')}
                        onBlur={() => setHover(null)}
                        onClick={() => toggleSlice('fund')}
                        onKeyDown={(e) => {
                            if (e.key === 'Enter' || e.key === ' ') {
                                e.preventDefault();
                                toggleSlice('fund');
                            }
                        }}
                    >
                        <title>{t('snap.fund')}</title>
                    </circle>
                    {holdMinor > 0 && (
                        <circle
                            className={`donut-seg donut-seg-hold${active && active !== 'hold' ? ' is-dim' : ''}${
                                active === 'hold' ? ' is-selected' : ''
                            }`}
                            cx="70"
                            cy="70"
                            r="54"
                            fill="none"
                            strokeWidth="16"
                            strokeDasharray={`${holdLen} ${CIRC - holdLen}`}
                            transform={`rotate(${holdAngle} 70 70)`}
                            tabIndex={0}
                            role="button"
                            aria-pressed={selected === 'hold'}
                            aria-label={t('snap.hold')}
                            onMouseEnter={() => setHover('hold')}
                            onMouseLeave={() => setHover(null)}
                            onFocus={() => setHover('hold')}
                            onBlur={() => setHover(null)}
                            onClick={() => toggleSlice('hold')}
                            onKeyDown={(e) => {
                                if (e.key === 'Enter' || e.key === ' ') {
                                    e.preventDefault();
                                    toggleSlice('hold');
                                }
                            }}
                        >
                            <title>{t('snap.hold')}</title>
                        </circle>
                    )}
                </svg>
                <div className="donut-center">
                    <small>{centerLabel}</small>
                    <strong>{centerAmount}</strong>
                </div>
            </div>
            <div className="donut-legend">
                {slices.map((s) => (
                    <button
                        key={s.key}
                        type="button"
                        className={`legend-item${active === s.key ? ' is-active' : ''}${
                            active && active !== s.key ? ' is-dim' : ''
                        }`}
                        aria-pressed={selected === s.key}
                        onMouseEnter={() => setHover(s.key)}
                        onMouseLeave={() => setHover(null)}
                        onFocus={() => setHover(s.key)}
                        onBlur={() => setHover(null)}
                        onClick={() => toggleSlice(s.key)}
                    >
                        <span className="lab">
                            <span className={`dot ${s.dotClass}`} />
                            <span>{s.label}</span>
                        </span>
                        <strong>{formatCompactMinor(s.amount, currency, lang, currenciesMap)}</strong>
                    </button>
                ))}
            </div>
        </div>
    );
}
