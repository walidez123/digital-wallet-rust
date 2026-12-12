import type { Currency } from '../types/wallet';

export type Lang = 'en' | 'ar';

const ARABIC_DIGITS = '٠١٢٣٤٥٦٧٨٩';

export function normalizeDigits(raw: string): string {
    return String(raw)
        .replace(/[٠-٩]/g, (ch) => String(ARABIC_DIGITS.indexOf(ch)))
        .replace(/٬/g, '')
        .replace(/٫/g, '.')
        .replace(/,/g, '')
        .trim();
}

export function getLocale(lang: Lang): string {
    return lang === 'ar' ? 'ar-EG' : 'en-US';
}

export function getMinorDigits(currencyCode: string, currencies?: Record<string, Currency>): number {
    const code = currencyCode.toUpperCase();
    return currencies?.[code]?.minor_unit_digits ?? 2;
}

export function minorToMajor(amountMinor: number, minorDigits = 2): number {
    const divisor = Math.pow(10, minorDigits);
    return amountMinor / divisor;
}

export function parseToMinor(rawInput: string, minorDigits = 2): number | null {
    const normalized = normalizeDigits(rawInput);
    if (!normalized) {
        return null;
    }
    const parsed = Number.parseFloat(normalized);
    if (!Number.isFinite(parsed) || parsed <= 0) {
        return null;
    }
    const multiplier = Math.pow(10, minorDigits);
    const minor = Math.round(parsed * multiplier);
    return Number.isFinite(minor) && minor > 0 ? minor : null;
}

export function formatMinor(
    amountMinor: number,
    currencyCode: string,
    lang: Lang,
    currencies?: Record<string, Currency>,
    signed = false,
): string {
    const code = (currencyCode || 'USD').toUpperCase();
    const digits = getMinorDigits(code, currencies);
    const major = minorToMajor(Math.abs(amountMinor), digits);
    const loc = getLocale(lang);

    let formatted: string;
    try {
        formatted = new Intl.NumberFormat(loc, {
            style: 'currency',
            currency: code,
            minimumFractionDigits: digits,
            maximumFractionDigits: digits,
        }).format(major);
    } catch {
        const sym = currencies?.[code]?.symbol ?? code;
        formatted = `${sym} ${major.toFixed(digits)}`;
    }

    if (signed) {
        if (amountMinor < 0) {
            return `−${formatted}`;
        }
        return `+${formatted}`;
    }
    return amountMinor < 0 ? `−${formatted}` : formatted;
}

export function formatCompactMinor(
    amountMinor: number,
    currencyCode: string,
    lang: Lang,
    currencies?: Record<string, Currency>,
): string {
    const code = (currencyCode || 'USD').toUpperCase();
    const digits = getMinorDigits(code, currencies);
    const major = minorToMajor(Math.abs(amountMinor), digits);
    const loc = getLocale(lang);
    try {
        return new Intl.NumberFormat(loc, {
            style: 'currency',
            currency: code,
            maximumFractionDigits: Math.round(major) === major ? 0 : digits,
        }).format(major);
    } catch {
        return `${code} ${Math.round(major)}`;
    }
}

export function parseTimestamp(value: string | number | null | undefined): Date | null {
    if (value === null || value === undefined || value === '') {
        return null;
    }
    if (typeof value === 'number') {
        const ms = value < 1_000_000_000_000 ? value * 1000 : value;
        const d = new Date(ms);
        return Number.isNaN(d.getTime()) ? null : d;
    }
    const asNumber = Number(value);
    if (!Number.isNaN(asNumber) && /^\d+(\.\d+)?$/.test(value.trim())) {
        const ms = asNumber < 1_000_000_000_000 ? asNumber * 1000 : asNumber;
        const d = new Date(ms);
        return Number.isNaN(d.getTime()) ? null : d;
    }
    const d = new Date(value);
    return Number.isNaN(d.getTime()) ? null : d;
}

export function formatDate(value: string | number | Date | null | undefined, lang: Lang): string {
    const d = value instanceof Date ? value : parseTimestamp(value);
    if (!d) {
        return '—';
    }
    return new Intl.DateTimeFormat(getLocale(lang), {
        day: 'numeric',
        month: 'short',
    }).format(d);
}

export function formatDateTime(value: string | number | Date | null | undefined, lang: Lang): string {
    const d = value instanceof Date ? value : parseTimestamp(value);
    if (!d) {
        return '—';
    }
    return new Intl.DateTimeFormat(getLocale(lang), {
        day: 'numeric',
        month: 'short',
        year: 'numeric',
        hour: '2-digit',
        minute: '2-digit',
    }).format(d);
}

export function formatPercent(ratio: number, lang: Lang): string {
    return new Intl.NumberFormat(getLocale(lang), {
        style: 'percent',
        maximumFractionDigits: 0,
    }).format(Math.max(0, Math.min(1, ratio)));
}

export function bpsToPercent(bps: number, lang: Lang): string {
    const pct = bps / 10000;
    return new Intl.NumberFormat(getLocale(lang), {
        style: 'percent',
        minimumFractionDigits: 1,
        maximumFractionDigits: 2,
    }).format(pct);
}

export function getInitials(name: string | undefined | null): string {
    if (!name) {
        return 'SW';
    }
    const parts = name.trim().split(/\s+/).filter(Boolean);
    if (parts.length === 0) {
        return 'SW';
    }
    if (parts.length === 1) {
        return parts[0].slice(0, 2).toUpperCase();
    }
    return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
}
