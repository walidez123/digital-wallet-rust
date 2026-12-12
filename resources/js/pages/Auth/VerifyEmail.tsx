import React, { useEffect, useRef, useState } from 'react';
import { Head, router } from '@inertiajs/react';
import { AuthShell } from '../../components/AppShell';
import { useAuth, usePreferences, useToast } from '../../context/AppProviders';
import { ApiError, authApi } from '../../lib/api';

export default function VerifyEmail() {
    const { user, loading, updateUserState, logout } = useAuth();
    const { t } = usePreferences();
    const { showToast } = useToast();

    const [digits, setDigits] = useState<string[]>(['', '', '', '', '', '']);
    const [cooldown, setCooldown] = useState(30);
    const [error, setError] = useState('');
    const [submitting, setSubmitting] = useState(false);
    const [resending, setResending] = useState(false);
    const inputRefs = useRef<Array<HTMLInputElement | null>>([]);

    useEffect(() => {
        if (loading) {
            return;
        }
        if (!user) {
            router.visit('/login');
            return;
        }
        if (user.email_verified) {
            const isStaff = user.is_super_admin || user.permissions.length > 0;
            router.visit(isStaff ? '/admin' : '/');
        }
    }, [loading, user]);

    useEffect(() => {
        if (cooldown <= 0) {
            return;
        }
        const timer = window.setInterval(() => {
            setCooldown((prev) => Math.max(0, prev - 1));
        }, 1000);
        return () => window.clearInterval(timer);
    }, [cooldown]);

    const code = digits.join('');

    const handleDigitChange = (index: number, raw: string) => {
        const clean = raw.replace(/\D/g, '').slice(-1);
        setDigits((prev) => {
            const next = [...prev];
            next[index] = clean;
            return next;
        });
        if (clean && index < 5) {
            inputRefs.current[index + 1]?.focus();
        }
    };

    const handleKeyDown = (index: number, e: React.KeyboardEvent<HTMLInputElement>) => {
        if (e.key === 'Backspace' && !digits[index] && index > 0) {
            inputRefs.current[index - 1]?.focus();
        }
    };

    const handlePaste = (e: React.ClipboardEvent<HTMLInputElement>) => {
        const text = e.clipboardData.getData('text').replace(/\D/g, '').slice(0, 6);
        if (text.length < 2) {
            return;
        }
        e.preventDefault();
        const next = ['', '', '', '', '', ''];
        text.split('').forEach((ch, idx) => {
            next[idx] = ch;
        });
        setDigits(next);
        inputRefs.current[Math.min(text.length, 5)]?.focus();
    };

    const handleSubmit = async (e: React.FormEvent) => {
        e.preventDefault();
        setError('');
        if (code.length !== 6) {
            setError('Enter all 6 digits of your verification code.');
            return;
        }
        setSubmitting(true);
        try {
            const res = await authApi.verifyEmail(code);
            updateUserState(res.user);
            showToast('Email verified.');
            const isStaff = res.user.is_super_admin || res.user.permissions.length > 0;
            router.visit(isStaff ? '/admin' : '/');
        } catch (err) {
            setError(err instanceof ApiError ? err.message : 'Verification failed.');
        } finally {
            setSubmitting(false);
        }
    };

    const handleResend = async () => {
        setError('');
        setResending(true);
        try {
            const res = await authApi.resendVerification();
            setCooldown(30);
            showToast(res.message);
        } catch (err) {
            setError(err instanceof ApiError ? err.message : 'Unable to resend code.');
        } finally {
            setResending(false);
        }
    };

    const handleLogout = async () => {
        await logout();
        router.visit('/login');
    };

    return (
        <AuthShell>
            <Head title={`${t('verify.title')} — ${t('brand')}`} />
            <section className="auth-wrap" aria-labelledby="verifyTitle">
                <div className="auth-head">
                    <h1 className="page-title" id="verifyTitle">
                        {t('verify.title')}
                    </h1>
                    <p className="page-sub">
                        {t('verify.sub')} <strong dir="ltr">{user?.email ?? ''}</strong>
                    </p>
                </div>
                <section className="panel">
                    {error && (
                        <p className="form-error" role="alert">
                            {error}
                        </p>
                    )}
                    <form onSubmit={(e) => void handleSubmit(e)} noValidate>
                        <div className="otp-row" role="group" aria-label="Verification code">
                            {digits.map((d, idx) => (
                                <input
                                    key={idx}
                                    ref={(el) => {
                                        inputRefs.current[idx] = el;
                                    }}
                                    className="otp-input"
                                    inputMode="numeric"
                                    autoComplete={idx === 0 ? 'one-time-code' : undefined}
                                    maxLength={1}
                                    aria-label={`Digit ${idx + 1}`}
                                    value={d}
                                    onChange={(e) => handleDigitChange(idx, e.target.value)}
                                    onKeyDown={(e) => handleKeyDown(idx, e)}
                                    onPaste={handlePaste}
                                />
                            ))}
                        </div>
                        <button type="submit" className="btn-primary" disabled={submitting || code.length !== 6}>
                            {submitting ? <span className="spinner" aria-hidden="true" /> : null}
                            <span>{t('verify.submit')}</span>
                        </button>
                    </form>
                    <p className="auth-alt">
                        <span>{t('verify.didnt')}</span>{' '}
                        <button
                            type="button"
                            className="linklike"
                            disabled={cooldown > 0 || resending}
                            onClick={() => void handleResend()}
                        >
                            {cooldown > 0 ? t('verify.resendIn', { s: cooldown }) : t('verify.resend')}
                        </button>
                    </p>
                    <p className="auth-alt">
                        <button type="button" className="linklike" onClick={() => void handleLogout()}>
                            {t('profile.logout')}
                        </button>
                    </p>
                </section>
            </section>
        </AuthShell>
    );
}
