import React, { useMemo, useRef, useState } from 'react';
import { useAuth, usePreferences } from '../context/AppProviders';
import { formatCompactMinor, formatDate, formatPercent, getLocale, parseTimestamp } from '../lib/format';
import type { StatementEntryRow } from '../types/wallet';

interface WeeklyChartProps {
    transactions: StatementEntryRow[];
    currency: string;
}

function dayKey(d: Date): string {
    const y = d.getFullYear();
    const m = String(d.getMonth() + 1).padStart(2, '0');
    const day = String(d.getDate()).padStart(2, '0');
    return `${y}-${m}-${day}`;
}

export function WeeklyChart({ transactions, currency }: WeeklyChartProps) {
    const { lang, t } = usePreferences();
    const { currenciesMap } = useAuth();
    const [selectedIdx, setSelectedIdx] = useState<number | null>(null);
    const [hoverIdx, setHoverIdx] = useState<number | null>(null);
    const [tipPos, setTipPos] = useState<{ x: number; y: number } | null>(null);
    const btnRefs = useRef<Array<HTMLButtonElement | null>>([]);

    const days = useMemo(() => {
        const now = new Date();
        const buckets: Array<{ date: Date; key: string; totalMinor: number }> = [];
        for (let i = 6; i >= 0; i -= 1) {
            const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() - i);
            buckets.push({ date: d, key: dayKey(d), totalMinor: 0 });
        }
        const indexByKey = new Map(buckets.map((b, idx) => [b.key, idx]));

        for (const row of transactions) {
            if (row.account_type !== 'user_main' || row.direction !== 'debit') {
                continue;
            }
            const dt = parseTimestamp(row.created_at);
            if (!dt) {
                continue;
            }
            const idx = indexByKey.get(dayKey(dt));
            if (idx !== undefined) {
                buckets[idx].totalMinor += Math.max(0, row.amount_minor);
            }
        }
        return buckets;
    }, [transactions]);

    const weekSumMinor = useMemo(() => days.reduce((acc, d) => acc + d.totalMinor, 0), [days]);
    const maxMinor = useMemo(() => Math.max(1, ...days.map((d) => d.totalMinor)), [days]);

    const activeIdx = hoverIdx ?? selectedIdx;
    const loc = getLocale(lang);
    const weekdayFmt = useMemo(() => new Intl.DateTimeFormat(loc, { weekday: 'short' }), [loc]);
    const fullDayFmt = useMemo(
        () => new Intl.DateTimeFormat(loc, { weekday: 'long', day: 'numeric', month: 'short' }),
        [loc],
    );

    const displayLabel = activeIdx !== null ? fullDayFmt.format(days[activeIdx].date) : t('chart.total');
    const displayAmountMinor = activeIdx !== null ? days[activeIdx].totalMinor : weekSumMinor;

    const handleKeyDown = (e: React.KeyboardEvent, idx: number) => {
        if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(e.key)) {
            return;
        }
        e.preventDefault();
        const rtl = lang === 'ar';
        let next = idx;
        if (e.key === 'Home') {
            next = 0;
        } else if (e.key === 'End') {
            next = days.length - 1;
        } else if ((e.key === 'ArrowRight' && !rtl) || (e.key === 'ArrowLeft' && rtl)) {
            next = Math.min(days.length - 1, idx + 1);
        } else {
            next = Math.max(0, idx - 1);
        }
        btnRefs.current[next]?.focus();
    };

    return (
        <section className="panel" aria-labelledby="chartTitle">
            <div className="panel-head">
                <div>
                    <h2 id="chartTitle">{t('chart.title')}</h2>
                    <p className="hint" style={{ margin: '2px 0 0' }}>
                        {t('chart.sub')}
                    </p>
                </div>
                <div className="chart-total">
                    <small>{displayLabel}</small>
                    <strong aria-live="polite">
                        {formatCompactMinor(displayAmountMinor, currency, lang, currenciesMap)}
                    </strong>
                </div>
            </div>

            <div className="chart" role="group" aria-label={t('chart.title')}>
                {days.map((d, i) => {
                    const isSelected = selectedIdx === i;
                    const isHovered = hoverIdx === i;
                    const pctHeight = d.totalMinor === 0 ? 4 : Math.max(8, Math.round((d.totalMinor / maxMinor) * 100));
                    return (
                        <button
                            key={d.key}
                            ref={(el) => {
                                btnRefs.current[i] = el;
                            }}
                            type="button"
                            className={`bar-col${isSelected ? ' selected' : ''}${isHovered ? ' is-hover' : ''}`}
                            aria-pressed={isSelected}
                            aria-label={`${formatDate(d.date, lang)}: ${formatCompactMinor(
                                d.totalMinor,
                                currency,
                                lang,
                                currenciesMap,
                            )}`}
                            onClick={() => setSelectedIdx((prev) => (prev === i ? null : i))}
                            onMouseEnter={(e) => {
                                setHoverIdx(i);
                                setTipPos({ x: e.clientX, y: e.clientY });
                            }}
                            onMouseMove={(e) => setTipPos({ x: e.clientX, y: e.clientY })}
                            onMouseLeave={() => {
                                setHoverIdx(null);
                                setTipPos(null);
                            }}
                            onFocus={() => setHoverIdx(i)}
                            onBlur={() => {
                                setHoverIdx(null);
                                setTipPos(null);
                            }}
                            onKeyDown={(e) => handleKeyDown(e, i)}
                        >
                            <span className="bar-val">
                                {formatCompactMinor(d.totalMinor, currency, lang, currenciesMap)}
                            </span>
                            <span className="bar" style={{ height: `${pctHeight}%` }} />
                            <span className="day">{weekdayFmt.format(d.date)}</span>
                        </button>
                    );
                })}
            </div>

            <div className="chart-legend">
                <span>
                    <i style={{ background: 'var(--bar, #888)' }} />
                    <span>{t('chart.legendDay')}</span>
                </span>
                <span>
                    <i style={{ background: 'var(--accent)' }} />
                    <span>{t('chart.legendSelected')}</span>
                </span>
            </div>

            {hoverIdx !== null && tipPos !== null && (
                <div
                    className="chart-tooltip"
                    style={{
                        left:
                            typeof window !== 'undefined' && tipPos.x + 190 > window.innerWidth
                                ? Math.max(8, tipPos.x - 180)
                                : tipPos.x + 14,
                        top:
                            typeof window !== 'undefined' && tipPos.y + 80 > window.innerHeight
                                ? Math.max(8, tipPos.y - 68)
                                : tipPos.y + 14,
                    }}
                >
                    <strong>{fullDayFmt.format(days[hoverIdx].date)}</strong>
                    <span>
                        {formatCompactMinor(days[hoverIdx].totalMinor, currency, lang, currenciesMap)} ·{' '}
                        {t('chart.ofWeek', {
                            pct: formatPercent(weekSumMinor > 0 ? days[hoverIdx].totalMinor / weekSumMinor : 0, lang),
                        })}
                    </span>
                </div>
            )}
        </section>
    );
}
