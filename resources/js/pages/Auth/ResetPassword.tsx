import React, { useState } from 'react';
import { Head, Link } from '@inertiajs/react';
import { AuthShell } from '../../components/AppShell';
import { Icon } from '../../components/Icons';
import { PasswordInput } from '../../components/PasswordInput';
import { usePreferences, useToast } from '../../context/AppProviders';
import { ApiError, authApi } from '../../lib/api';

export default function ResetPassword() {
    const { t } = usePreferences();
    const { showToast } = useToast();

    const [step, setStep] = useState<'request' | 'reset' | 'done'>('request');
    const [email, setEmail] = useState('');
    const [token, setToken] = useState('');
    const [password, setPassword] = useState('');
    const [passwordConfirmation, setPasswordConfirmation] = useState('');
    const [error, setError] = useState('');
    const [submitting, setSubmitting] = useState(false);

    const handleSendToken = async (e: React.FormEvent) => {
        e.preventDefault();
        setError('');
        if (!email.trim()) {
            setError('Please enter your email address.');
            return;
        }
        setSubmitting(true);
        try {
            const res = await authApi.forgotPassword(email.trim());
            showToast(res.message);
            setStep('reset');
        } catch (err) {
            setError(err instanceof ApiError ? err.message : 'Unable to request password reset.');
        } finally {
            setSubmitting(false);
        }
    };

    const handleReset = async (e: React.FormEvent) => {
        e.preventDefault();
        setError('');
        if (!token.trim() || !password) {
            setError('Please enter the reset token and your new password.');
            return;
        }
        if (password !== passwordConfirmation) {
            setError('Passwords do not match.');
            return;
        }
        setSubmitting(true);
        try {
            const res = await authApi.resetPassword({
                email: email.trim(),
                token: token.trim(),
                password,
                password_confirmation: passwordConfirmation,
            });
            showToast(res.message);
            setStep('done');
        } catch (err) {
            setError(err instanceof ApiError ? err.message : 'Unable to reset password.');
        } finally {
            setSubmitting(false);
        }
    };

    return (
        <AuthShell>
            <Head title={`${t('reset.title')} — ${t('brand')}`} />
            <section className="auth-wrap" aria-labelledby="resetTitle">
                <div className="auth-head">
                    <h1 className="page-title" id="resetTitle">
                        {t('reset.title')}
                    </h1>
                    <p className="page-sub">{t('reset.sub')}</p>
                </div>
                <section className="panel">
                    {error && (
                        <p className="form-error" role="alert">
                            {error}
                        </p>
                    )}

                    {step === 'request' && (
                        <form onSubmit={(e) => void handleSendToken(e)} noValidate>
                            <div className="field">
                                <label htmlFor="resetEmail">{t('register.email')}</label>
                                <input
                                    id="resetEmail"
                                    type="email"
                                    autoComplete="email"
                                    placeholder="sara@example.com"
                                    value={email}
                                    onChange={(e) => setEmail(e.target.value)}
                                />
                            </div>
                            <button type="submit" className="btn-primary" disabled={submitting}>
                                {submitting ? <span className="spinner" aria-hidden="true" /> : null}
                                <span>{t('reset.sendBtn')}</span>
                            </button>
                        </form>
                    )}

                    {step === 'reset' && (
                        <form onSubmit={(e) => void handleReset(e)} noValidate>
                            <div className="field">
                                <label htmlFor="resetToken">{t('reset.tokenLabel')}</label>
                                <input
                                    id="resetToken"
                                    type="text"
                                    autoComplete="one-time-code"
                                    value={token}
                                    onChange={(e) => setToken(e.target.value)}
                                />
                            </div>
                            <div className="field">
                                <label htmlFor="resetNewPass">{t('security.newPassword')}</label>
                                <PasswordInput
                                    id="resetNewPass"
                                    autoComplete="new-password"
                                    value={password}
                                    onChange={(e) => setPassword(e.target.value)}
                                />
                            </div>
                            <div className="field">
                                <label htmlFor="resetConfirmPass">{t('security.confirmPassword')}</label>
                                <PasswordInput
                                    id="resetConfirmPass"
                                    autoComplete="new-password"
                                    value={passwordConfirmation}
                                    onChange={(e) => setPasswordConfirmation(e.target.value)}
                                />
                            </div>
                            <button type="submit" className="btn-primary" disabled={submitting}>
                                {submitting ? <span className="spinner" aria-hidden="true" /> : null}
                                <span>{t('reset.submitBtn')}</span>
                            </button>
                        </form>
                    )}

                    {step === 'done' && (
                        <div className="center">
                            <span className="success-icon">
                                <Icon name="check" />
                            </span>
                            <h2>{t('reset.doneTitle')}</h2>
                            <p className="page-sub" style={{ marginBottom: 18 }}>
                                {t('reset.doneBody')}
                            </p>
                            <Link className="btn-primary" href="/login">
                                {t('reset.back')}
                            </Link>
                        </div>
                    )}

                    {step !== 'done' && (
                        <p className="auth-alt">
                            <Link href="/login">{t('reset.back')}</Link>
                        </p>
                    )}
                </section>
            </section>
        </AuthShell>
    );
}
