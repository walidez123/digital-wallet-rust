import React, { useEffect } from 'react';
import { Link, router } from '@inertiajs/react';
import { useAuth, usePreferences } from '../context/AppProviders';
import { getInitials } from '../lib/format';
import { ThemePickerButton, ZoomControls } from './AppShell';
import { DashboardSkeleton } from './DashboardSkeleton';
import { Icon, type IconName } from './Icons';

export type AdminSectionId =
    | 'overview'
    | 'deposits'
    | 'withdrawals'
    | 'users'
    | 'settings'
    | 'fx'
    | 'treasury'
    | 'savings'
    | 'support'
    | 'rbac'
    | 'audit';

export interface AdminNavItem {
    id: AdminSectionId;
    label: string;
    icon: IconName;
    badge?: number;
}

interface AdminShellProps {
    navItems: AdminNavItem[];
    activeSection: AdminSectionId;
    onSelectSection: (id: AdminSectionId) => void;
    children: React.ReactNode;
}

export function AdminShell({ navItems, activeSection, onSelectSection, children }: AdminShellProps) {
    const { user, loading, isAdmin, logout } = useAuth();
    const { mode, toggleMode, lang, toggleLang, t } = usePreferences();

    useEffect(() => {
        if (loading) {
            return;
        }
        if (!user) {
            router.visit('/login');
            return;
        }
        if (!user.email_verified) {
            router.visit('/verify');
        }
    }, [loading, user]);

    const handleLogout = async () => {
        await logout();
        router.visit('/login');
    };

    const showLoading = loading || !user || !user.email_verified;

    return (
        <>
            <a className="skip-link" href="#adminMain">
                {t('skip')}
            </a>

            <div id="zoomRoot">
                <header className="demo-bar">
                    <div className="demo-bar-inner">
                        <Link href="/admin" className="demo-id" style={{ gap: 10 }}>
                            <strong>{t('brand')}</strong>
                            <span
                                className="dw-badge dw-badge--warn"
                                style={{
                                    borderColor: 'rgb(255 255 255 / 0.2)',
                                    fontSize: '0.7rem',
                                }}
                            >
                                {user?.is_super_admin ? t('admin.roleSuper') : t('admin.roleStaff')}
                            </span>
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

                            {user && (
                                <span className="top-user">
                                    <span className="avatar top-avatar" aria-hidden="true">
                                        {getInitials(user.name)}
                                    </span>
                                    <span className="top-user-name">{user.name}</span>
                                </span>
                            )}

                            <button type="button" className="lang-toggle" onClick={toggleLang}>
                                {lang === 'ar' ? 'EN' : 'العربية'}
                            </button>

                            <button
                                type="button"
                                className="btn-ghost btn-sm"
                                style={{
                                    color: '#f2f2f2',
                                    background: 'transparent',
                                    borderColor: 'rgb(255 255 255 / 0.2)',
                                }}
                                onClick={() => void handleLogout()}
                            >
                                {t('profile.logout')}
                            </button>
                        </div>
                    </div>
                </header>

                {showLoading ? (
                    <div className="app">
                        <main className="main" id="adminMain">
                            <DashboardSkeleton />
                        </main>
                    </div>
                ) : !isAdmin ? (
                    <div className="app">
                        <main className="main" id="adminMain">
                            <section className="panel">
                                <h1 style={{ marginBottom: 8 }}>{t('admin.title')}</h1>
                                <p className="page-sub" style={{ marginBottom: 16 }}>
                                    {t('admin.denied')}
                                </p>
                                <Link href="/" className="btn-primary btn-sm">
                                    {t('common.backDashboard')}
                                </Link>
                            </section>
                        </main>
                    </div>
                ) : (
                    <div className="admin-shell">
                        <aside className="admin-sidebar" aria-label={t('admin.title')}>
                            <div className="admin-sidebar-label">{t('admin.consoleLabel')}</div>
                            <nav className="admin-nav">
                                {navItems.map((item) => (
                                    <button
                                        key={item.id}
                                        type="button"
                                        className={`admin-nav-btn${activeSection === item.id ? ' active' : ''}`}
                                        aria-current={activeSection === item.id ? 'page' : undefined}
                                        onClick={() => onSelectSection(item.id)}
                                    >
                                        <Icon name={item.icon} />
                                        <span>{item.label}</span>
                                        {typeof item.badge === 'number' && item.badge > 0 && (
                                            <span className="admin-badge-count">{item.badge}</span>
                                        )}
                                    </button>
                                ))}
                            </nav>
                        </aside>

                        <main className="admin-main" id="adminMain" tabIndex={-1}>
                            {children}
                        </main>
                    </div>
                )}
            </div>

            <ZoomControls />
        </>
    );
}
