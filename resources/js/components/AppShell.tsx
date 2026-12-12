import React, { useEffect, useRef, useState } from 'react';
import { Link, router, usePage } from '@inertiajs/react';
import {
    type ThemeName,
    useAuth,
    useNotifications,
    usePreferences,
    useSearch,
    useToast,
} from '../context/AppProviders';
import { formatDateTime, getInitials } from '../lib/format';
import { DashboardSkeleton } from './DashboardSkeleton';
import { Icon, type IconName } from './Icons';

interface AppShellProps {
    children: React.ReactNode;
    allowFrozen?: boolean;
    requireAuth?: boolean;
}

export function ZoomControls() {
    const { zoom, setZoom, lang, t } = usePreferences();
    const zoomLabel = new Intl.NumberFormat(lang === 'ar' ? 'ar-EG' : 'en-US', {
        style: 'percent',
        maximumFractionDigits: 0,
    }).format(zoom);

    return (
        <div className="float-stack">
            <div className="zoom-float" role="group" aria-label={t('zoom.label')}>
                <span className="visually-hidden">{t('zoom.label')}</span>
                <button
                    type="button"
                    aria-label={t('zoom.out')}
                    disabled={zoom <= 0.8}
                    onClick={() => setZoom(zoom - 0.1)}
                >
                    −
                </button>
                <button type="button" className="zoom-level" aria-label={t('zoom.reset')} onClick={() => setZoom(1)}>
                    {zoomLabel}
                </button>
                <button
                    type="button"
                    aria-label={t('zoom.in')}
                    disabled={zoom >= 1.5}
                    onClick={() => setZoom(zoom + 0.1)}
                >
                    +
                </button>
            </div>
        </div>
    );
}

export function ThemePickerButton() {
    const { theme, setTheme, t } = usePreferences();
    const [open, setOpen] = useState(false);
    const wrapRef = useRef<HTMLSpanElement | null>(null);

    useEffect(() => {
        if (!open) {
            return;
        }
        const onDocClick = (e: MouseEvent) => {
            if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) {
                setOpen(false);
            }
        };
        const onKey = (e: KeyboardEvent) => {
            if (e.key === 'Escape') {
                setOpen(false);
            }
        };
        document.addEventListener('click', onDocClick);
        document.addEventListener('keydown', onKey);
        return () => {
            document.removeEventListener('click', onDocClick);
            document.removeEventListener('keydown', onKey);
        };
    }, [open]);

    const options: Array<{ id: ThemeName; label: string; swatchClass: string }> = [
        { id: 'midnight', label: t('theme.midnight'), swatchClass: 'swatch-midnight' },
        { id: 'oasis', label: t('theme.oasis'), swatchClass: 'swatch-oasis' },
        { id: 'pearl', label: t('theme.pearl'), swatchClass: 'swatch-pearl' },
    ];

    return (
        <span className="theme-wrap" ref={wrapRef}>
            <button
                type="button"
                className="icon-btn top-icon-btn"
                aria-haspopup="true"
                aria-expanded={open}
                aria-label={t('theme.title')}
                onClick={(e) => {
                    e.stopPropagation();
                    setOpen((prev) => !prev);
                }}
            >
                <Icon name="palette" />
            </button>
            {open && (
                <div className="theme-popover" role="dialog" aria-label={t('theme.title')}>
                    <div className="theme-popover-title">{t('theme.title')}</div>
                    {options.map((opt) => (
                        <button
                            key={opt.id}
                            type="button"
                            className="theme-option"
                            aria-pressed={theme === opt.id}
                            onClick={() => {
                                setTheme(opt.id);
                                setOpen(false);
                            }}
                        >
                            <span className={`swatch ${opt.swatchClass}`} />
                            <span>{opt.label}</span>
                        </button>
                    ))}
                </div>
            )}
        </span>
    );
}

export function AuthShell({ children }: { children: React.ReactNode }) {
    const { mode, toggleMode, lang, toggleLang, t } = usePreferences();

    return (
        <>
            <div id="zoomRoot">
                <header className="demo-bar">
                    <div className="demo-bar-inner">
                        <Link href="/login" className="demo-id">
                            <strong>{t('brand')}</strong>
                        </Link>
                        <div style={{ marginInlineStart: 'auto', display: 'flex', alignItems: 'center', gap: 10 }}>
                            <ThemePickerButton />
                            <button
                                type="button"
                                className="icon-btn top-icon-btn"
                                aria-label={mode === 'dark' ? t('mode.toLight') : t('mode.toDark')}
                                onClick={toggleMode}
                            >
                                <Icon name={mode === 'dark' ? 'sun' : 'moon'} />
                            </button>
                            <button type="button" className="lang-toggle" onClick={toggleLang}>
                                {lang === 'ar' ? 'EN' : 'العربية'}
                            </button>
                        </div>
                    </div>
                </header>
                <div className="app">
                    <main className="main" id="main" tabIndex={-1}>
                        {children}
                    </main>
                </div>
            </div>
            <ZoomControls />
        </>
    );
}

export function AppShell({ children, requireAuth = true }: AppShellProps) {
    const { url } = usePage();
    const { user, loading, isAdmin } = useAuth();
    const { mode, toggleMode, lang, toggleLang, t } = usePreferences();
    const { notifications, unreadCount, markRead, markAllRead } = useNotifications();
    const { query, setQuery } = useSearch();
    const { showToast } = useToast();

    const [notifOpen, setNotifOpen] = useState(false);
    const notifRef = useRef<HTMLSpanElement | null>(null);

    const currentPath = url.split('?')[0];

    useEffect(() => {
        if (!requireAuth || loading) {
            return;
        }
        if (!user) {
            router.visit('/login');
            return;
        }
        if (!user.email_verified && currentPath !== '/verify') {
            router.visit('/verify');
            return;
        }
        if (isAdmin) {
            router.visit('/admin');
        }
    }, [requireAuth, loading, user, isAdmin, currentPath]);

    useEffect(() => {
        if (!notifOpen) {
            return;
        }
        const onDocClick = (e: MouseEvent) => {
            if (notifRef.current && !notifRef.current.contains(e.target as Node)) {
                setNotifOpen(false);
            }
        };
        const onKey = (e: KeyboardEvent) => {
            if (e.key === 'Escape') {
                setNotifOpen(false);
            }
        };
        document.addEventListener('click', onDocClick);
        document.addEventListener('keydown', onKey);
        return () => {
            document.removeEventListener('click', onDocClick);
            document.removeEventListener('keydown', onKey);
        };
    }, [notifOpen]);

    const navItems: Array<{ href: string; label: string; icon: IconName }> = [
        { href: '/', label: t('nav.overview'), icon: 'home' },
        { href: '/savings', label: t('nav.savings'), icon: 'chart' },
        { href: '/social', label: t('nav.social'), icon: 'users' },
        { href: '/support', label: t('nav.support'), icon: 'lifebuoy' },
    ];

    const handleMarkAll = async () => {
        try {
            await markAllRead();
            showToast(t('notif.toastRead'));
        } catch {
            // Ignored
        }
    };

    const showLoadingState = requireAuth && (loading || !user || !user.email_verified || isAdmin);

    return (
        <>
            <a className="skip-link" href="#main">
                {t('skip')}
            </a>

            <div id="zoomRoot">
                <header className="demo-bar">
                    <div className="demo-bar-inner">
                        <Link href="/" className="demo-id">
                            <strong>{t('brand')}</strong>
                        </Link>

                        <nav className="top-nav" aria-label="Primary">
                            {navItems.map((item) => (
                                <Link
                                    key={item.href}
                                    href={item.href}
                                    className={currentPath === item.href ? 'active' : undefined}
                                >
                                    {item.label}
                                </Link>
                            ))}
                        </nav>

                        <div className="searchbox">
                            <Icon name="search" />
                            <input
                                type="search"
                                value={query}
                                onChange={(e) => setQuery(e.target.value)}
                                placeholder={t('search.ph')}
                                aria-label={t('search.ph')}
                            />
                        </div>

                        <span className="notif-wrap" ref={notifRef}>
                            <button
                                type="button"
                                className="icon-btn top-icon-btn notif-btn"
                                aria-haspopup="true"
                                aria-expanded={notifOpen}
                                aria-label={t('notif.aria')}
                                onClick={(e) => {
                                    e.stopPropagation();
                                    setNotifOpen((prev) => !prev);
                                }}
                            >
                                <Icon name="bell" />
                                {unreadCount > 0 && <span className="notif-badge">{unreadCount}</span>}
                            </button>
                            {notifOpen && (
                                <section className="notif-panel" aria-label={t('notif.title')}>
                                    <div className="notif-head">
                                        <h2>{t('notif.title')}</h2>
                                        <button
                                            type="button"
                                            className="notif-markall"
                                            onClick={() => void handleMarkAll()}
                                        >
                                            {t('notif.markAll')}
                                        </button>
                                    </div>
                                    {notifications.length === 0 ? (
                                        <p className="notif-empty">{t('notif.empty')}</p>
                                    ) : (
                                        <ul className="notif-list">
                                            {notifications.slice(0, 6).map((n) => (
                                                <li key={n.id}>
                                                    <button
                                                        type="button"
                                                        className={`notif-item${n.read_at ? ' is-read' : ''}`}
                                                        onClick={() => {
                                                            if (!n.read_at) {
                                                                void markRead(n.id);
                                                            }
                                                        }}
                                                    >
                                                        <span className="notif-ic" aria-hidden="true">
                                                            <Icon name="bell" />
                                                        </span>
                                                        <span className="notif-main">
                                                            <span className="notif-title">{n.title}</span>
                                                            <span className="notif-body">{n.body}</span>
                                                            <span className="notif-time">
                                                                {formatDateTime(n.created_at, lang)}
                                                            </span>
                                                        </span>
                                                        <span className="notif-dot" aria-hidden="true" />
                                                    </button>
                                                </li>
                                            ))}
                                        </ul>
                                    )}
                                    <Link
                                        className="notif-viewall"
                                        href="/notifications"
                                        onClick={() => setNotifOpen(false)}
                                    >
                                        {t('notif.viewAll')}
                                    </Link>
                                </section>
                            )}
                        </span>

                        <ThemePickerButton />

                        <button
                            type="button"
                            className="icon-btn top-icon-btn"
                            aria-label={mode === 'dark' ? t('mode.toLight') : t('mode.toDark')}
                            onClick={toggleMode}
                        >
                            <Icon name={mode === 'dark' ? 'sun' : 'moon'} />
                        </button>

                        {user && (
                            <Link href="/profile" className="top-user">
                                <span className="avatar top-avatar" aria-hidden="true">
                                    {getInitials(user.name)}
                                </span>
                                <span className="top-user-name">{user.name.split(' ')[0]}</span>
                                <Icon name="chevron" className="ic chev" />
                            </Link>
                        )}

                        <button type="button" className="lang-toggle" onClick={toggleLang}>
                            {lang === 'ar' ? 'EN' : 'العربية'}
                        </button>
                    </div>
                </header>

                <div className="app">
                    <main className="main" id="main" tabIndex={-1}>
                        {showLoadingState ? (
                            <DashboardSkeleton />
                        ) : (
                            <>
                                {user?.status === 'frozen' && (
                                    <div className="dw-alert dw-alert--danger" role="alert">
                                        <span className="dw-alert-body">
                                            <Icon name="lock" />
                                            <span>
                                                {t('banner.frozen', {
                                                    reason: user.frozen_reason ?? 'Administrative review',
                                                })}
                                            </span>
                                        </span>
                                        {currentPath !== '/support' && (
                                            <Link href="/support" className="btn-ghost btn-sm">
                                                {t('banner.frozenCta')}
                                            </Link>
                                        )}
                                    </div>
                                )}
                                {user && !user.has_pin && currentPath !== '/profile' && (
                                    <div className="dw-alert dw-alert--warn" role="status">
                                        <span className="dw-alert-body">
                                            <Icon name="shield" />
                                            <span>{t('banner.pinMissing')}</span>
                                        </span>
                                        <Link href="/profile" className="btn-ghost btn-sm">
                                            {t('banner.pinCta')}
                                        </Link>
                                    </div>
                                )}
                                {children}
                            </>
                        )}
                    </main>
                </div>
            </div>

            <nav className="bottom-nav" aria-label="Primary mobile">
                <ul>
                    {navItems.slice(0, 4).map((item) => (
                        <li key={item.href}>
                            <Link href={item.href} className={currentPath === item.href ? 'active' : undefined}>
                                <Icon name={item.icon} />
                                <span>{item.label}</span>
                            </Link>
                        </li>
                    ))}
                    <li>
                        <Link href="/profile" className={currentPath === '/profile' ? 'active' : undefined}>
                            <Icon name="settings" />
                            <span>{t('nav.profile')}</span>
                        </Link>
                    </li>
                </ul>
            </nav>

            <ZoomControls />
        </>
    );
}
