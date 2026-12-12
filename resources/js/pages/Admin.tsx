import { useCallback, useEffect, useMemo, useState } from 'react';
import { Head } from '@inertiajs/react';
import { AdminShell, type AdminNavItem, type AdminSectionId } from '../components/AdminShell';
import { AdminAuditSection } from '../components/admin/AdminAuditSection';
import { AdminFxSection } from '../components/admin/AdminFxSection';
import { AdminOverviewSection } from '../components/admin/AdminOverviewSection';
import { AdminRbacSection } from '../components/admin/AdminRbacSection';
import { AdminSavingsSection } from '../components/admin/AdminSavingsSection';
import { AdminSettingsSection } from '../components/admin/AdminSettingsSection';
import { AdminSupportSection } from '../components/admin/AdminSupportSection';
import { AdminTransactionsSection } from '../components/admin/AdminTransactionsSection';
import { AdminTreasurySection } from '../components/admin/AdminTreasurySection';
import { AdminUsersSection } from '../components/admin/AdminUsersSection';
import { useAuth, usePreferences } from '../context/AppProviders';
import { adminApi } from '../lib/api';

const VALID_SECTIONS: AdminSectionId[] = [
    'overview',
    'deposits',
    'withdrawals',
    'users',
    'settings',
    'fx',
    'treasury',
    'savings',
    'support',
    'rbac',
    'audit',
];

function initialSectionFromUrl(): AdminSectionId {
    if (typeof window === 'undefined') {
        return 'overview';
    }
    const raw = new URLSearchParams(window.location.search).get('section');
    if (raw && VALID_SECTIONS.includes(raw as AdminSectionId)) {
        return raw as AdminSectionId;
    }
    return 'overview';
}

export default function Admin() {
    const { isAdmin, hasPermission } = useAuth();
    const { t } = usePreferences();

    const [activeSection, setActiveSection] = useState<AdminSectionId>(() => initialSectionFromUrl());
    const [pendingDeposits, setPendingDeposits] = useState(0);
    const [pendingWithdrawals, setPendingWithdrawals] = useState(0);
    const [openTickets, setOpenTickets] = useState(0);

    const refreshCounts = useCallback(async () => {
        if (!isAdmin) {
            return;
        }
        try {
            const [dRes, wRes, sRes] = await Promise.all([
                hasPermission('deposits.review') ? adminApi.deposits('pending') : Promise.resolve(null),
                hasPermission('withdrawals.review') ? adminApi.withdrawals('pending') : Promise.resolve(null),
                hasPermission('support.manage') ? adminApi.supportTickets({ status: 'open' }) : Promise.resolve(null),
            ]);
            if (dRes) {
                setPendingDeposits(dRes.total ?? dRes.data.length);
            }
            if (wRes) {
                setPendingWithdrawals(wRes.total ?? wRes.data.length);
            }
            if (sRes) {
                setOpenTickets(sRes.total ?? sRes.data.length);
            }
        } catch {
            // Non-blocking badge refresh
        }
    }, [isAdmin, hasPermission]);

    useEffect(() => {
        void refreshCounts();
    }, [refreshCounts]);

    const navItems = useMemo<AdminNavItem[]>(() => {
        const items: AdminNavItem[] = [{ id: 'overview', label: t('admin.nav.overview'), icon: 'home' }];
        if (hasPermission('deposits.review')) {
            items.push({
                id: 'deposits',
                label: t('admin.nav.deposits'),
                icon: 'plus',
                badge: pendingDeposits,
            });
        }
        if (hasPermission('withdrawals.review')) {
            items.push({
                id: 'withdrawals',
                label: t('admin.nav.withdrawals'),
                icon: 'receive',
                badge: pendingWithdrawals,
            });
        }
        if (hasPermission('users.view')) {
            items.push({ id: 'users', label: t('admin.nav.users'), icon: 'users' });
        }
        if (hasPermission('settings.manage')) {
            items.push({ id: 'settings', label: t('admin.nav.settings'), icon: 'settings' });
        }
        if (hasPermission('fx.manage')) {
            items.push({ id: 'fx', label: t('admin.nav.fx'), icon: 'fx' });
        }
        if (hasPermission('treasury.view')) {
            items.push({ id: 'treasury', label: t('admin.nav.treasury'), icon: 'wallet' });
        }
        if (hasPermission('savings.manage')) {
            items.push({ id: 'savings', label: t('admin.nav.savings'), icon: 'chart' });
        }
        if (hasPermission('support.manage')) {
            items.push({
                id: 'support',
                label: t('admin.nav.support'),
                icon: 'lifebuoy',
                badge: openTickets,
            });
        }
        if (hasPermission('roles.manage') || hasPermission('staff.manage')) {
            items.push({ id: 'rbac', label: t('admin.nav.rbac'), icon: 'shield' });
        }
        if (hasPermission('audit.view')) {
            items.push({ id: 'audit', label: t('admin.nav.audit'), icon: 'activity' });
        }
        return items;
    }, [hasPermission, pendingDeposits, pendingWithdrawals, openTickets, t]);

    const effectiveSection = useMemo<AdminSectionId>(() => {
        if (navItems.some((item) => item.id === activeSection)) {
            return activeSection;
        }
        return navItems[0]?.id ?? 'overview';
    }, [navItems, activeSection]);

    const handleSelectSection = (id: AdminSectionId) => {
        setActiveSection(id);
        if (typeof window !== 'undefined') {
            const url = new URL(window.location.href);
            url.searchParams.set('section', id);
            window.history.replaceState({}, '', url.toString());
        }
    };

    const handleCountsRefresh = useCallback(() => {
        void refreshCounts();
    }, [refreshCounts]);

    return (
        <AdminShell navItems={navItems} activeSection={effectiveSection} onSelectSection={handleSelectSection}>
            <Head title={`${t('admin.title')} — ${t('brand')}`} />

            {effectiveSection === 'overview' && (
                <AdminOverviewSection
                    pendingDepositsCount={pendingDeposits}
                    pendingWithdrawalsCount={pendingWithdrawals}
                    openTicketsCount={openTickets}
                    onNavigate={handleSelectSection}
                    onCountsChange={handleCountsRefresh}
                />
            )}
            {effectiveSection === 'deposits' && (
                <AdminTransactionsSection mode="deposits" onChanged={handleCountsRefresh} />
            )}
            {effectiveSection === 'withdrawals' && (
                <AdminTransactionsSection mode="withdrawals" onChanged={handleCountsRefresh} />
            )}
            {effectiveSection === 'users' && <AdminUsersSection />}
            {effectiveSection === 'settings' && <AdminSettingsSection />}
            {effectiveSection === 'fx' && <AdminFxSection />}
            {effectiveSection === 'treasury' && <AdminTreasurySection />}
            {effectiveSection === 'savings' && <AdminSavingsSection />}
            {effectiveSection === 'support' && <AdminSupportSection onChanged={handleCountsRefresh} />}
            {effectiveSection === 'rbac' && <AdminRbacSection />}
            {effectiveSection === 'audit' && <AdminAuditSection />}
        </AdminShell>
    );
}
