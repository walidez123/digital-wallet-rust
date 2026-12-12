import { Head, Link } from '@inertiajs/react';
import { AuthShell } from '../components/AppShell';
import { useAuth } from '../context/AppProviders';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    const { isAdmin } = useAuth();

    return (
        <AuthShell>
            <Head title={`${error.status} — Sahl`} />
            <section className="auth-wrap">
                <div className="panel center">
                    <h1 className="page-title" style={{ marginBottom: 8 }}>
                        {error.status}
                    </h1>
                    <p className="page-sub" style={{ marginBottom: 18 }}>
                        {error.message}
                    </p>
                    <Link href={isAdmin ? '/admin' : '/'} className="btn-primary btn-sm">
                        {isAdmin ? 'Back to Admin Console' : 'Back to Sahl Wallet'}
                    </Link>
                </div>
            </section>
        </AuthShell>
    );
}
