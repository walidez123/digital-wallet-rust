import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { authApi, clearStoredToken, getStoredToken, ledgerApi, notificationsApi, setStoredToken } from '../lib/api';
import type { Lang } from '../lib/format';
import { translate } from '../lib/i18n';
import type { Currency, ExchangeRate, UserNotification, UserSummary } from '../types/wallet';

export type ThemeName = 'midnight' | 'oasis' | 'pearl';
export type ColorMode = 'dark' | 'light';

const PREFS_KEY = 'sahl-prefs-v1';

interface StoredPrefs {
    theme: ThemeName;
    mode: ColorMode;
    lang: Lang;
    zoom: number;
}

function readStoredPrefs(): StoredPrefs {
    const defaults: StoredPrefs = { theme: 'midnight', mode: 'dark', lang: 'en', zoom: 1 };
    if (typeof window === 'undefined') {
        return defaults;
    }
    try {
        const raw = window.localStorage.getItem(PREFS_KEY);
        if (!raw) {
            return defaults;
        }
        const parsed = JSON.parse(raw) as Partial<StoredPrefs>;
        return {
            theme:
                parsed.theme === 'oasis' || parsed.theme === 'pearl' || parsed.theme === 'midnight'
                    ? parsed.theme
                    : 'midnight',
            mode: parsed.mode === 'light' || parsed.mode === 'dark' ? parsed.mode : 'dark',
            lang: parsed.lang === 'ar' ? 'ar' : 'en',
            zoom: typeof parsed.zoom === 'number' && parsed.zoom >= 0.8 && parsed.zoom <= 1.5 ? parsed.zoom : 1,
        };
    } catch {
        return defaults;
    }
}

function writeStoredPrefs(prefs: StoredPrefs): void {
    if (typeof window === 'undefined') {
        return;
    }
    try {
        window.localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
    } catch {
        // Ignore storage errors
    }
}

/* ---------- Preferences Context ---------- */
interface PreferencesContextValue extends StoredPrefs {
    setTheme: (theme: ThemeName) => void;
    setMode: (mode: ColorMode) => void;
    toggleMode: () => void;
    setLang: (lang: Lang) => void;
    toggleLang: () => void;
    setZoom: (zoom: number) => void;
    t: (key: string, vars?: Record<string, string | number>) => string;
}

const PreferencesContext = createContext<PreferencesContextValue | null>(null);

export function usePreferences(): PreferencesContextValue {
    const ctx = useContext(PreferencesContext);
    if (!ctx) {
        throw new Error('usePreferences must be used within AppProviders');
    }
    return ctx;
}

/* ---------- Toast Context ---------- */
interface ToastState {
    message: string;
    tone: 'default' | 'error';
    visible: boolean;
}

interface ToastContextValue {
    showToast: (message: string, tone?: 'default' | 'error') => void;
}

const ToastContext = createContext<ToastContextValue | null>(null);

export function useToast(): ToastContextValue {
    const ctx = useContext(ToastContext);
    if (!ctx) {
        throw new Error('useToast must be used within AppProviders');
    }
    return ctx;
}

/* ---------- Auth Context ---------- */
interface AuthContextValue {
    user: UserSummary | null;
    token: string | null;
    loading: boolean;
    currencies: Currency[];
    currenciesMap: Record<string, Currency>;
    exchangeRates: ExchangeRate[];
    login: (identifier: string, password: string) => Promise<UserSummary>;
    register: (payload: {
        name: string;
        username: string;
        email: string;
        mobile: string;
        default_currency: string;
        password: string;
        password_confirmation: string;
    }) => Promise<UserSummary>;
    logout: () => Promise<void>;
    refreshUser: () => Promise<UserSummary | null>;
    setSession: (token: string, user: UserSummary) => void;
    updateUserState: (user: UserSummary) => void;
    hasPermission: (permission: string) => boolean;
    isAdmin: boolean;
}

const AuthContext = createContext<AuthContextValue | null>(null);

export function useAuth(): AuthContextValue {
    const ctx = useContext(AuthContext);
    if (!ctx) {
        throw new Error('useAuth must be used within AppProviders');
    }
    return ctx;
}

/* ---------- Notifications Context ---------- */
interface NotificationsContextValue {
    notifications: UserNotification[];
    unreadCount: number;
    loading: boolean;
    refresh: () => Promise<void>;
    markRead: (id: number) => Promise<void>;
    markAllRead: () => Promise<void>;
}

const NotificationsContext = createContext<NotificationsContextValue | null>(null);

export function useNotifications(): NotificationsContextValue {
    const ctx = useContext(NotificationsContext);
    if (!ctx) {
        throw new Error('useNotifications must be used within AppProviders');
    }
    return ctx;
}

/* ---------- Search Context ---------- */
interface SearchContextValue {
    query: string;
    setQuery: (q: string) => void;
}

const SearchContext = createContext<SearchContextValue | null>(null);

export function useSearch(): SearchContextValue {
    const ctx = useContext(SearchContext);
    if (!ctx) {
        throw new Error('useSearch must be used within AppProviders');
    }
    return ctx;
}

/* ---------- Combined Provider ---------- */
export function AppProviders({ children }: { children: React.ReactNode }) {
    const [prefs, setPrefs] = useState<StoredPrefs>(() => readStoredPrefs());
    const [toast, setToast] = useState<ToastState>({ message: '', tone: 'default', visible: false });
    const toastTimer = useRef<number | null>(null);

    const [token, setToken] = useState<string | null>(() => getStoredToken());
    const [user, setUser] = useState<UserSummary | null>(null);
    const [authLoading, setAuthLoading] = useState<boolean>(() => Boolean(getStoredToken()));
    const [currencies, setCurrencies] = useState<Currency[]>([]);
    const [exchangeRates, setExchangeRates] = useState<ExchangeRate[]>([]);

    const [notifications, setNotifications] = useState<UserNotification[]>([]);
    const [unreadCount, setUnreadCount] = useState(0);
    const [notifLoading, setNotifLoading] = useState(false);

    const [query, setQuery] = useState('');

    // Sync preferences to DOM and localStorage
    useEffect(() => {
        writeStoredPrefs(prefs);
        if (typeof document !== 'undefined') {
            const d = document.documentElement;
            d.dataset.theme = prefs.theme;
            d.dataset.mode = prefs.mode;
            d.lang = prefs.lang;
            d.dir = prefs.lang === 'ar' ? 'rtl' : 'ltr';
            d.style.setProperty('--zoom', String(prefs.zoom));
        }
    }, [prefs]);

    const showToast = useCallback((message: string, tone: 'default' | 'error' = 'default') => {
        if (toastTimer.current !== null && typeof window !== 'undefined') {
            window.clearTimeout(toastTimer.current);
        }
        setToast({ message, tone, visible: true });
        if (typeof window !== 'undefined') {
            toastTimer.current = window.setTimeout(() => {
                setToast((prev) => ({ ...prev, visible: false }));
            }, 3600);
        }
    }, []);

    const syncUserPref = useCallback(
        (patch: { locale?: 'en' | 'ar'; theme?: 'light' | 'dark' }) => {
            if (user && user.email_verified) {
                void authApi.updateProfile(patch).then(
                    (res) => setUser(res.user),
                    () => undefined,
                );
            }
        },
        [user],
    );

    const setTheme = useCallback((theme: ThemeName) => {
        setPrefs((prev) => ({ ...prev, theme }));
    }, []);

    const setMode = useCallback(
        (mode: ColorMode) => {
            setPrefs((prev) => ({ ...prev, mode }));
            syncUserPref({ theme: mode });
        },
        [syncUserPref],
    );

    const toggleMode = useCallback(() => {
        setPrefs((prev) => {
            const next: ColorMode = prev.mode === 'dark' ? 'light' : 'dark';
            syncUserPref({ theme: next });
            return { ...prev, mode: next };
        });
    }, [syncUserPref]);

    const setLang = useCallback(
        (lang: Lang) => {
            setPrefs((prev) => ({ ...prev, lang }));
            syncUserPref({ locale: lang });
        },
        [syncUserPref],
    );

    const toggleLang = useCallback(() => {
        setPrefs((prev) => {
            const next: Lang = prev.lang === 'ar' ? 'en' : 'ar';
            syncUserPref({ locale: next });
            return { ...prev, lang: next };
        });
    }, [syncUserPref]);

    const setZoom = useCallback((zoom: number) => {
        const clamped = Math.round(Math.min(1.5, Math.max(0.8, zoom)) * 10) / 10;
        setPrefs((prev) => ({ ...prev, zoom: clamped }));
    }, []);

    const t = useCallback(
        (key: string, vars?: Record<string, string | number>) => translate(prefs.lang, key, vars),
        [prefs.lang],
    );

    // Load public currencies on mount
    useEffect(() => {
        void ledgerApi
            .currencies()
            .then((res) => {
                setCurrencies(res.currencies);
                setExchangeRates(res.exchange_rates);
            })
            .catch(() => undefined);
    }, []);

    const refreshUser = useCallback(async (): Promise<UserSummary | null> => {
        const stored = getStoredToken();
        if (!stored) {
            setToken(null);
            setUser(null);
            setAuthLoading(false);
            return null;
        }
        try {
            const res = await authApi.me();
            setToken(stored);
            setUser(res.user);
            return res.user;
        } catch {
            clearStoredToken();
            setToken(null);
            setUser(null);
            return null;
        } finally {
            setAuthLoading(false);
        }
    }, []);

    useEffect(() => {
        void refreshUser();
    }, [refreshUser]);

    const setSession = useCallback((newToken: string, newUser: UserSummary) => {
        setStoredToken(newToken);
        setToken(newToken);
        setUser(newUser);
        setAuthLoading(false);
    }, []);

    const login = useCallback(
        async (identifier: string, password: string): Promise<UserSummary> => {
            const res = await authApi.login({
                identifier,
                password,
                device_name: 'sahl-web',
            });
            setSession(res.token, res.user);
            return res.user;
        },
        [setSession],
    );

    const register = useCallback(
        async (payload: {
            name: string;
            username: string;
            email: string;
            mobile: string;
            default_currency: string;
            password: string;
            password_confirmation: string;
        }): Promise<UserSummary> => {
            const res = await authApi.register({
                ...payload,
                device_name: 'sahl-web',
            });
            setSession(res.token, res.user);
            return res.user;
        },
        [setSession],
    );

    const logout = useCallback(async (): Promise<void> => {
        try {
            if (getStoredToken()) {
                await authApi.logout();
            }
        } catch {
            // Clear local session even if token already expired
        } finally {
            clearStoredToken();
            setToken(null);
            setUser(null);
            setNotifications([]);
            setUnreadCount(0);
        }
    }, []);

    const currenciesMap = useMemo(() => {
        const map: Record<string, Currency> = {};
        for (const c of currencies) {
            map[c.code.toUpperCase()] = c;
        }
        return map;
    }, [currencies]);

    const isAdmin = useMemo(() => Boolean(user && (user.is_super_admin || user.permissions.length > 0)), [user]);

    const hasPermission = useCallback(
        (permission: string) => {
            if (!user) {
                return false;
            }
            return user.is_super_admin || user.permissions.includes(permission);
        },
        [user],
    );

    // Notifications refresh
    const refreshNotifications = useCallback(async () => {
        if (!user || !user.email_verified) {
            setNotifications([]);
            setUnreadCount(0);
            return;
        }
        setNotifLoading(true);
        try {
            const res = await notificationsApi.list(false);
            setNotifications(res.notifications.data ?? []);
            setUnreadCount(res.unread_count ?? 0);
        } catch {
            // Non-blocking
        } finally {
            setNotifLoading(false);
        }
    }, [user]);

    useEffect(() => {
        void refreshNotifications();
        if (!user || !user.email_verified || typeof window === 'undefined') {
            return;
        }
        const id = window.setInterval(() => {
            if (document.visibilityState === 'visible') {
                void refreshNotifications();
            }
        }, 30_000);
        return () => window.clearInterval(id);
    }, [user, refreshNotifications]);

    const markRead = useCallback(async (id: number) => {
        await notificationsApi.markRead(id);
        setNotifications((prev) =>
            prev.map((n) => (n.id === id && !n.read_at ? { ...n, read_at: new Date().toISOString() } : n)),
        );
        setUnreadCount((prev) => Math.max(0, prev - 1));
    }, []);

    const markAllRead = useCallback(async () => {
        await notificationsApi.markAllRead();
        const nowIso = new Date().toISOString();
        setNotifications((prev) => prev.map((n) => (n.read_at ? n : { ...n, read_at: nowIso })));
        setUnreadCount(0);
    }, []);

    const prefsValue = useMemo<PreferencesContextValue>(
        () => ({
            ...prefs,
            setTheme,
            setMode,
            toggleMode,
            setLang,
            toggleLang,
            setZoom,
            t,
        }),
        [prefs, setTheme, setMode, toggleMode, setLang, toggleLang, setZoom, t],
    );

    const authValue = useMemo<AuthContextValue>(
        () => ({
            user,
            token,
            loading: authLoading,
            currencies,
            currenciesMap,
            exchangeRates,
            login,
            register,
            logout,
            refreshUser,
            setSession,
            updateUserState: setUser,
            hasPermission,
            isAdmin,
        }),
        [
            user,
            token,
            authLoading,
            currencies,
            currenciesMap,
            exchangeRates,
            login,
            register,
            logout,
            refreshUser,
            setSession,
            hasPermission,
            isAdmin,
        ],
    );

    const notifValue = useMemo<NotificationsContextValue>(
        () => ({
            notifications,
            unreadCount,
            loading: notifLoading,
            refresh: refreshNotifications,
            markRead,
            markAllRead,
        }),
        [notifications, unreadCount, notifLoading, refreshNotifications, markRead, markAllRead],
    );

    const searchValue = useMemo<SearchContextValue>(() => ({ query, setQuery }), [query]);

    return (
        <PreferencesContext.Provider value={prefsValue}>
            <ToastContext.Provider value={{ showToast }}>
                <AuthContext.Provider value={authValue}>
                    <NotificationsContext.Provider value={notifValue}>
                        <SearchContext.Provider value={searchValue}>
                            {children}
                            <div
                                className={`toast${toast.visible ? ' show' : ''}`}
                                role="status"
                                aria-live="polite"
                                style={toast.tone === 'error' ? { border: '1px solid var(--danger)' } : undefined}
                            >
                                <svg className="ic" viewBox="0 0 24 24" aria-hidden="true">
                                    {toast.tone === 'error' ? (
                                        <path d="M6 6l12 12M18 6 6 18" />
                                    ) : (
                                        <path d="m4.5 12.5 5 5L19.5 7" />
                                    )}
                                </svg>
                                <span>{toast.message}</span>
                            </div>
                        </SearchContext.Provider>
                    </NotificationsContext.Provider>
                </AuthContext.Provider>
            </ToastContext.Provider>
        </PreferencesContext.Provider>
    );
}
