import React, { useEffect, useState } from 'react';
import { Head, Link, router } from '@inertiajs/react';
import { AuthShell } from '../../components/AppShell';
import { PasswordInput } from '../../components/PasswordInput';
import { useAuth, usePreferences, useToast } from '../../context/AppProviders';
import { ApiError } from '../../lib/api';

export default function Login() {
    const { user, loading, login } = useAuth();
    const { t } = usePreferences();
    const { showToast } = useToast();

    const [identifier, setIdentifier] = useState('');
    const [password, setPassword] = useState('');
    const [error, setError] = useState('');
    const [submitting, setSubmitting] = useState(false);

    useEffect(() => {
        if (!loading && user) {
            if (!user.email_verified) {
                router.visit('/verify');
                return;
            }
            const isStaff = user.is_super_admin || user.permissions.length > 0;
            router.visit(isStaff ? '/admin' : '/');
        }
    }, [loading, user]);

    const handleSubmit = async (e: React.FormEvent) => {
        e.preventDefault();
        setError('');
        if (!identifier.trim()) {
            setError('Please enter your email, @username, or mobile number.');
            return;
        }
        if (!password) {
            setError('Please enter your password.');
            return;
        }
        setSubmitting(true);
        try {
            const loggedIn = await login(identifier.trim(), password);
            showToast(t('login.title'));
            if (!loggedIn.email_verified) {
                router.visit('/verify');
                return;
            }
            const isStaff = loggedIn.is_super_admin || loggedIn.permissions.length > 0;
            router.visit(isStaff ? '/admin' : '/');
        } catch (err) {
            setError(err instanceof ApiError ? err.message : 'Unable to sign in.');
        } finally {
            setSubmitting(false);
        }
    };

    return (
        <AuthShell>
            <Head title={`${t('login.submit')} — ${t('brand')}`} />
            <section className="auth-wrap" aria-labelledby="loginTitle">
                <div className="auth-head">
                    <h1 className="page-title" id="loginTitle">
                        {t('login.title')}
                    </h1>
                    <p className="page-sub">{t('login.sub')}</p>
                </div>
                <section className="panel">
                    {error && (
                        <p className="form-error" role="alert">
                            {error}
                        </p>
                    )}
                    <form onSubmit={(e) => void handleSubmit(e)} noValidate>
                        <div className="field">
                            <label htmlFor="loginIdentifier">{t('login.identifier')}</label>
                            <input
                                id="loginIdentifier"
                                type="text"
                                autoComplete="username"
                                placeholder="sara@example.com or @sara_m"
                                value={identifier}
                                onChange={(e) => setIdentifier(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="loginPassword">{t('login.password')}</label>
                            <PasswordInput
                                id="loginPassword"
                                autoComplete="current-password"
                                value={password}
                                onChange={(e) => setPassword(e.target.value)}
                            />
                        </div>
                        <div className="auth-between">
                            <span />
                            <Link className="back-link" href="/reset-password">
                                {t('login.forgot')}
                            </Link>
                        </div>
                        <button type="submit" className="btn-primary" disabled={submitting}>
                            {submitting ? <span className="spinner" aria-hidden="true" /> : null}
                            <span>{t('login.submit')}</span>
                        </button>
                    </form>
                    <p className="auth-alt">
                        <span>{t('login.noAccount')}</span> <Link href="/register">{t('login.createLink')}</Link>
                    </p>
                </section>
            </section>
        </AuthShell>
    );
}
