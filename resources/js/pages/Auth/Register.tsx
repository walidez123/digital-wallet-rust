import React, { useEffect, useState } from 'react';
import { Head, Link, router } from '@inertiajs/react';
import { AuthShell } from '../../components/AppShell';
import { PasswordInput } from '../../components/PasswordInput';
import { useAuth, usePreferences, useToast } from '../../context/AppProviders';
import { ApiError } from '../../lib/api';

const FALLBACK_CURRENCIES = [
    { code: 'USD', name: 'US Dollar', symbol: '$' },
    { code: 'EGP', name: 'Egyptian Pound', symbol: 'E£' },
    { code: 'SAR', name: 'Saudi Riyal', symbol: 'SAR' },
    { code: 'AED', name: 'UAE Dirham', symbol: 'AED' },
    { code: 'EUR', name: 'Euro', symbol: '€' },
];

export default function Register() {
    const { user, loading, currencies, register } = useAuth();
    const { t } = usePreferences();
    const { showToast } = useToast();

    const [name, setName] = useState('');
    const [username, setUsername] = useState('');
    const [email, setEmail] = useState('');
    const [mobile, setMobile] = useState('');
    const [defaultCurrency, setDefaultCurrency] = useState('USD');
    const [password, setPassword] = useState('');
    const [passwordConfirmation, setPasswordConfirmation] = useState('');
    const [agreed, setAgreed] = useState(false);
    const [error, setError] = useState('');
    const [submitting, setSubmitting] = useState(false);

    useEffect(() => {
        if (!loading && user) {
            router.visit(user.email_verified ? '/' : '/verify');
        }
    }, [loading, user]);

    const currencyOptions = currencies.length > 0 ? currencies : FALLBACK_CURRENCIES;

    const handleSubmit = async (e: React.FormEvent) => {
        e.preventDefault();
        setError('');
        if (!name.trim() || !username.trim() || !email.trim() || !mobile.trim() || !password) {
            setError('Please complete all required fields.');
            return;
        }
        if (password !== passwordConfirmation) {
            setError('Passwords do not match.');
            return;
        }
        if (!agreed) {
            setError('Please accept the terms of service to continue.');
            return;
        }
        setSubmitting(true);
        try {
            await register({
                name: name.trim(),
                username: username.trim().replace(/^@+/, ''),
                email: email.trim(),
                mobile: mobile.trim(),
                default_currency: defaultCurrency,
                password,
                password_confirmation: passwordConfirmation,
            });
            showToast('Account created — verify your email to continue.');
            router.visit('/verify');
        } catch (err) {
            setError(err instanceof ApiError ? err.message : 'Unable to register.');
        } finally {
            setSubmitting(false);
        }
    };

    return (
        <AuthShell>
            <Head title={`${t('register.submit')} — ${t('brand')}`} />
            <section className="auth-wrap" aria-labelledby="registerTitle">
                <div className="auth-head">
                    <h1 className="page-title" id="registerTitle">
                        {t('register.title')}
                    </h1>
                    <p className="page-sub">{t('register.sub')}</p>
                </div>
                <section className="panel">
                    {error && (
                        <p className="form-error" role="alert">
                            {error}
                        </p>
                    )}
                    <form onSubmit={(e) => void handleSubmit(e)} noValidate>
                        <div className="form-grid2">
                            <div className="field">
                                <label htmlFor="regName">{t('register.name')}</label>
                                <input
                                    id="regName"
                                    type="text"
                                    autoComplete="name"
                                    value={name}
                                    onChange={(e) => setName(e.target.value)}
                                />
                            </div>
                            <div className="field">
                                <label htmlFor="regUsername">{t('register.username')}</label>
                                <input
                                    id="regUsername"
                                    type="text"
                                    placeholder="sara_m"
                                    value={username}
                                    onChange={(e) => setUsername(e.target.value)}
                                />
                            </div>
                        </div>

                        <div className="field">
                            <label htmlFor="regEmail">{t('register.email')}</label>
                            <input
                                id="regEmail"
                                type="email"
                                autoComplete="email"
                                placeholder="sara@example.com"
                                value={email}
                                onChange={(e) => setEmail(e.target.value)}
                            />
                        </div>

                        <div className="form-grid2">
                            <div className="field">
                                <label htmlFor="regMobile">{t('register.mobile')}</label>
                                <input
                                    id="regMobile"
                                    type="tel"
                                    autoComplete="tel"
                                    placeholder="+201001234567"
                                    value={mobile}
                                    onChange={(e) => setMobile(e.target.value)}
                                />
                            </div>
                            <div className="field">
                                <label htmlFor="regCurrency">{t('register.currency')}</label>
                                <select
                                    id="regCurrency"
                                    value={defaultCurrency}
                                    onChange={(e) => setDefaultCurrency(e.target.value)}
                                >
                                    {currencyOptions.map((c) => (
                                        <option key={c.code} value={c.code}>
                                            {c.code} — {c.name}
                                        </option>
                                    ))}
                                </select>
                            </div>
                        </div>

                        <div className="form-grid2">
                            <div className="field">
                                <label htmlFor="regPassword">{t('register.password')}</label>
                                <PasswordInput
                                    id="regPassword"
                                    autoComplete="new-password"
                                    value={password}
                                    onChange={(e) => setPassword(e.target.value)}
                                />
                            </div>
                            <div className="field">
                                <label htmlFor="regConfirm">{t('register.confirm')}</label>
                                <PasswordInput
                                    id="regConfirm"
                                    autoComplete="new-password"
                                    value={passwordConfirmation}
                                    onChange={(e) => setPasswordConfirmation(e.target.value)}
                                />
                            </div>
                        </div>

                        <div className="auth-between">
                            <label className="check-row">
                                <input type="checkbox" checked={agreed} onChange={(e) => setAgreed(e.target.checked)} />
                                <span>{t('register.terms')}</span>
                            </label>
                        </div>

                        <button type="submit" className="btn-primary" disabled={submitting}>
                            {submitting ? <span className="spinner" aria-hidden="true" /> : null}
                            <span>{t('register.submit')}</span>
                        </button>
                    </form>
                    <p className="auth-alt">
                        <span>{t('register.haveAccount')}</span> <Link href="/login">{t('login.submit')}</Link>
                    </p>
                </section>
            </section>
        </AuthShell>
    );
}
