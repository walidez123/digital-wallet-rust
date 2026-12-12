import React, { useEffect, useState } from 'react';
import { Head, Link, router } from '@inertiajs/react';
import { AppShell } from '../components/AppShell';
import { Icon } from '../components/Icons';
import { Modal } from '../components/Modal';
import { PasswordInput } from '../components/PasswordInput';
import { type ThemeName, useAuth, usePreferences, useToast } from '../context/AppProviders';
import { ApiError, authApi } from '../lib/api';
import { formatDate, getInitials } from '../lib/format';

export default function Profile() {
    const { user, updateUserState, logout } = useAuth();
    const { theme, setTheme, mode, toggleMode, lang, toggleLang, t } = usePreferences();
    const { showToast } = useToast();

    const [name, setName] = useState(user?.name ?? '');
    const [profileError, setProfileError] = useState('');
    const [profileBusy, setProfileBusy] = useState(false);

    const [currentPassword, setCurrentPassword] = useState('');
    const [newPassword, setNewPassword] = useState('');
    const [confirmPassword, setConfirmPassword] = useState('');
    const [passError, setPassError] = useState('');
    const [passBusy, setPassBusy] = useState(false);

    const [pinPassword, setPinPassword] = useState('');
    const [pinValue, setPinValue] = useState('');
    const [pinError, setPinError] = useState('');
    const [pinBusy, setPinBusy] = useState(false);

    const [deactOpen, setDeactOpen] = useState(false);
    const [deactPass, setDeactPass] = useState('');
    const [deactPin, setDeactPin] = useState('');
    const [deactError, setDeactError] = useState('');
    const [deactBusy, setDeactBusy] = useState(false);

    useEffect(() => {
        if (user?.name) {
            setName(user.name);
        }
    }, [user?.name]);

    const handleSaveProfile = async (e: React.FormEvent) => {
        e.preventDefault();
        setProfileError('');
        if (!name.trim()) {
            setProfileError('Name cannot be empty.');
            return;
        }
        setProfileBusy(true);
        try {
            const res = await authApi.updateProfile({ name: name.trim() });
            updateUserState(res.user);
            showToast(t('profile.saved'));
        } catch (err) {
            setProfileError(err instanceof ApiError ? err.message : 'Unable to save profile.');
        } finally {
            setProfileBusy(false);
        }
    };

    const handleUpdatePassword = async (e: React.FormEvent) => {
        e.preventDefault();
        setPassError('');
        if (!currentPassword || !newPassword) {
            setPassError('Enter your current and new password.');
            return;
        }
        if (newPassword !== confirmPassword) {
            setPassError('New passwords do not match.');
            return;
        }
        setPassBusy(true);
        try {
            const res = await authApi.updatePassword({
                current_password: currentPassword,
                password: newPassword,
                password_confirmation: confirmPassword,
            });
            setCurrentPassword('');
            setNewPassword('');
            setConfirmPassword('');
            showToast(res.message);
        } catch (err) {
            setPassError(err instanceof ApiError ? err.message : 'Unable to update password.');
        } finally {
            setPassBusy(false);
        }
    };

    const handleSetPin = async (e: React.FormEvent) => {
        e.preventDefault();
        setPinError('');
        if (!pinPassword || !/^\d{4,6}$/.test(pinValue.trim())) {
            setPinError('Enter your current password and a 4–6 digit numeric PIN.');
            return;
        }
        setPinBusy(true);
        try {
            const res = await authApi.setPin({
                current_password: pinPassword,
                pin: pinValue.trim(),
            });
            setPinPassword('');
            setPinValue('');
            if (user) {
                updateUserState({ ...user, has_pin: true });
            }
            showToast(res.message);
        } catch (err) {
            if (err instanceof ApiError && err.code === 'invalid_credentials') {
                setPinError(t('security.pinBadPassword'));
            } else {
                setPinError(err instanceof ApiError ? err.message : 'Unable to save PIN.');
            }
        } finally {
            setPinBusy(false);
        }
    };

    const handleLogoutOthers = async () => {
        try {
            const res = await authApi.logoutOtherDevices();
            showToast(res.message);
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to revoke other sessions.', 'error');
        }
    };

    const handleLogout = async () => {
        await logout();
        router.visit('/login');
    };

    const handleDeactivate = async (e: React.FormEvent) => {
        e.preventDefault();
        setDeactError('');
        if (!deactPass) {
            setDeactError('Enter your password to confirm deactivation.');
            return;
        }
        setDeactBusy(true);
        try {
            await authApi.deactivate({
                password: deactPass,
                pin: deactPin.trim() || undefined,
            });
            await logout();
            router.visit('/login');
        } catch (err) {
            setDeactError(err instanceof ApiError ? err.message : 'Unable to deactivate account.');
        } finally {
            setDeactBusy(false);
        }
    };

    const themeChoices: Array<{ id: ThemeName; label: string; swatch: string }> = [
        { id: 'midnight', label: t('theme.midnight'), swatch: 'swatch-midnight' },
        { id: 'oasis', label: t('theme.oasis'), swatch: 'swatch-oasis' },
        { id: 'pearl', label: t('theme.pearl'), swatch: 'swatch-pearl' },
    ];

    return (
        <AppShell allowFrozen>
            <Head title={`${t('profile.title')} — ${t('brand')}`} />
            <section className="page-wrap">
                <div className="page-head">
                    <Link className="back-link" href="/">
                        <Icon name="arrow-left" />
                        <span>{t('common.backDashboard')}</span>
                    </Link>
                </div>

                <div className="col">
                    <section className="panel">
                        <div className="profile-hero">
                            <span className="avatar avatar-lg" aria-hidden="true">
                                {getInitials(user?.name)}
                            </span>
                            <div>
                                <h1 className="page-title">{user?.name}</h1>
                                <p className="page-sub">
                                    @{user?.username} · {user?.default_currency} ·{' '}
                                    {user?.created_at ? formatDate(user.created_at, lang) : ''}
                                </p>
                            </div>
                            <span
                                className={`dw-badge ${
                                    user?.status === 'active' ? 'dw-badge--success' : 'dw-badge--danger'
                                }`}
                                style={{ marginInlineStart: 'auto' }}
                            >
                                {user?.status}
                            </span>
                        </div>
                    </section>

                    {/* Personal Details */}
                    <section className="panel">
                        <div className="panel-head">
                            <h2>{t('profile.details')}</h2>
                        </div>
                        {profileError && (
                            <p className="form-error" role="alert">
                                {profileError}
                            </p>
                        )}
                        <form onSubmit={(e) => void handleSaveProfile(e)} noValidate>
                            <div className="field">
                                <label htmlFor="profileName">{t('register.name')}</label>
                                <input
                                    id="profileName"
                                    type="text"
                                    value={name}
                                    onChange={(e) => setName(e.target.value)}
                                />
                            </div>
                            <button type="submit" className="btn-primary" disabled={profileBusy}>
                                {profileBusy ? <span className="spinner" aria-hidden="true" /> : null}
                                <span>{t('profile.save')}</span>
                            </button>
                        </form>
                    </section>

                    {/* Account Info */}
                    <section className="panel">
                        <div className="panel-head">
                            <h2>{t('profile.accountTitle')}</h2>
                        </div>
                        <div className="sum-row" style={{ borderTop: 0 }}>
                            <span className="lab">{t('profile.accountId')}</span>
                            <span className="val">SAHL-{user?.id}</span>
                        </div>
                        <div className="sum-row">
                            <span className="lab">{t('profile.username')}</span>
                            <span className="val" dir="ltr">
                                @{user?.username}
                            </span>
                        </div>
                        <div className="sum-row">
                            <span className="lab">{t('profile.email')}</span>
                            <span className="val">{user?.email}</span>
                        </div>
                        <div className="sum-row">
                            <span className="lab">{t('profile.mobile')}</span>
                            <span className="val" dir="ltr">
                                {user?.mobile}
                            </span>
                        </div>
                        <div className="sum-row">
                            <span className="lab">{t('profile.currency')}</span>
                            <span className="val">{user?.default_currency}</span>
                        </div>
                        <div className="sum-row">
                            <span className="lab">{t('profile.pinStatus')}</span>
                            <span className="val">{user?.has_pin ? t('profile.pinSet') : t('profile.pinUnset')}</span>
                        </div>
                    </section>

                    {/* Appearance & Language */}
                    <section className="panel">
                        <div className="panel-head">
                            <h2>{t('prefs.title')}</h2>
                        </div>
                        <div className="pref-row">
                            <div className="pref-text">
                                <strong>{t('pref.theme')}</strong>
                            </div>
                            <div className="dw-seg">
                                {themeChoices.map((c) => (
                                    <button
                                        key={c.id}
                                        type="button"
                                        aria-pressed={theme === c.id}
                                        onClick={() => setTheme(c.id)}
                                    >
                                        <span className={`swatch ${c.swatch}`} />
                                        <span>{c.label}</span>
                                    </button>
                                ))}
                            </div>
                        </div>
                        <div className="pref-row">
                            <div className="pref-text">
                                <strong>{t('pref.dark')}</strong>
                                <small>{t('pref.darkDesc')}</small>
                            </div>
                            <label className="switch">
                                <input type="checkbox" checked={mode === 'dark'} onChange={toggleMode} />
                                <span className="track" />
                            </label>
                        </div>
                        <div className="pref-row">
                            <div className="pref-text">
                                <strong>{t('pref.lang')}</strong>
                            </div>
                            <button type="button" className="btn-ghost btn-sm" onClick={toggleLang}>
                                {lang === 'ar' ? 'English' : 'العربية'}
                            </button>
                        </div>
                    </section>

                    {/* Transaction PIN */}
                    <section className="panel">
                        <div className="panel-head">
                            <h2>{t('security.pinTitle')}</h2>
                            <span className="hint">{t('security.pinHint')}</span>
                        </div>
                        {pinError && (
                            <p className="form-error" role="alert">
                                {pinError}
                            </p>
                        )}
                        <form onSubmit={(e) => void handleSetPin(e)} noValidate>
                            <div className="form-grid2">
                                <div className="field">
                                    <label htmlFor="pinCurPass">{t('security.accountPassword')}</label>
                                    <PasswordInput
                                        id="pinCurPass"
                                        autoComplete="current-password"
                                        placeholder={t('security.accountPasswordPh')}
                                        value={pinPassword}
                                        onChange={(e) => setPinPassword(e.target.value)}
                                    />
                                </div>
                                <div className="field">
                                    <label htmlFor="pinNewVal">{t('security.newPin')}</label>
                                    <input
                                        id="pinNewVal"
                                        type="password"
                                        inputMode="numeric"
                                        autoComplete="off"
                                        maxLength={6}
                                        placeholder="1234"
                                        value={pinValue}
                                        onChange={(e) => setPinValue(e.target.value)}
                                    />
                                </div>
                            </div>
                            <button type="submit" className="btn-primary" disabled={pinBusy}>
                                {pinBusy ? <span className="spinner" aria-hidden="true" /> : null}
                                <span>{t('security.updatePin')}</span>
                            </button>
                        </form>
                    </section>

                    {/* Change Password */}
                    <section className="panel">
                        <div className="panel-head">
                            <h2>{t('security.passwordTitle')}</h2>
                        </div>
                        {passError && (
                            <p className="form-error" role="alert">
                                {passError}
                            </p>
                        )}
                        <form onSubmit={(e) => void handleUpdatePassword(e)} noValidate>
                            <div className="field">
                                <label htmlFor="secCurPass">{t('security.currentPassword')}</label>
                                <PasswordInput
                                    id="secCurPass"
                                    autoComplete="current-password"
                                    value={currentPassword}
                                    onChange={(e) => setCurrentPassword(e.target.value)}
                                />
                            </div>
                            <div className="form-grid2">
                                <div className="field">
                                    <label htmlFor="secNewPass">{t('security.newPassword')}</label>
                                    <PasswordInput
                                        id="secNewPass"
                                        autoComplete="new-password"
                                        value={newPassword}
                                        onChange={(e) => setNewPassword(e.target.value)}
                                    />
                                </div>
                                <div className="field">
                                    <label htmlFor="secConfPass">{t('security.confirmPassword')}</label>
                                    <PasswordInput
                                        id="secConfPass"
                                        autoComplete="new-password"
                                        value={confirmPassword}
                                        onChange={(e) => setConfirmPassword(e.target.value)}
                                    />
                                </div>
                            </div>
                            <button type="submit" className="btn-primary" disabled={passBusy}>
                                {passBusy ? <span className="spinner" aria-hidden="true" /> : null}
                                <span>{t('security.updatePassword')}</span>
                            </button>
                        </form>
                    </section>

                    <div className="btn-row">
                        <button
                            type="button"
                            className="btn-ghost"
                            style={{ flex: 1 }}
                            onClick={() => void handleLogoutOthers()}
                        >
                            {t('profile.logoutOthers')}
                        </button>
                        <button
                            type="button"
                            className="btn-danger"
                            style={{ flex: 1 }}
                            onClick={() => void handleLogout()}
                        >
                            {t('profile.logout')}
                        </button>
                    </div>

                    <button
                        type="button"
                        className="btn-danger"
                        onClick={() => {
                            setDeactError('');
                            setDeactOpen(true);
                        }}
                    >
                        {t('profile.deactivate')}
                    </button>
                </div>
            </section>

            <Modal open={deactOpen} onClose={() => setDeactOpen(false)} title={t('profile.deactivate')}>
                <form onSubmit={(e) => void handleDeactivate(e)} noValidate>
                    {deactError && (
                        <p className="form-error" role="alert">
                            {deactError}
                        </p>
                    )}
                    <div className="field">
                        <label htmlFor="deactPass">{t('security.currentPassword')}</label>
                        <PasswordInput
                            id="deactPass"
                            value={deactPass}
                            onChange={(e) => setDeactPass(e.target.value)}
                        />
                    </div>
                    {user?.has_pin && (
                        <div className="field">
                            <label htmlFor="deactPin">{t('common.pin')}</label>
                            <input
                                id="deactPin"
                                type="password"
                                inputMode="numeric"
                                maxLength={6}
                                value={deactPin}
                                onChange={(e) => setDeactPin(e.target.value)}
                            />
                        </div>
                    )}
                    <button type="submit" className="btn-danger" disabled={deactBusy}>
                        {t('profile.deactivate')}
                    </button>
                </form>
            </Modal>
        </AppShell>
    );
}
