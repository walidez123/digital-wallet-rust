import { useState } from 'react';
import { Head, Link } from '@inertiajs/react';
import { AppShell } from '../components/AppShell';
import { Icon } from '../components/Icons';
import { useNotifications, usePreferences, useToast } from '../context/AppProviders';
import { formatDateTime } from '../lib/format';

export default function Notifications() {
    const { lang, t } = usePreferences();
    const { notifications, markRead, markAllRead } = useNotifications();
    const { showToast } = useToast();
    const [unreadOnly, setUnreadOnly] = useState(false);

    const shown = unreadOnly ? notifications.filter((n) => !n.read_at) : notifications;

    const handleMarkAll = async () => {
        try {
            await markAllRead();
            showToast(t('notif.toastRead'));
        } catch {
            // Ignored
        }
    };

    return (
        <AppShell>
            <Head title={`${t('notif.title')} — ${t('brand')}`} />
            <section className="page-wrap" aria-labelledby="notifPageTitle">
                <div className="page-head">
                    <Link className="back-link" href="/">
                        <Icon name="arrow-left" />
                        <span>{t('common.backDashboard')}</span>
                    </Link>
                    <span className="spacer" />
                    <button
                        type="button"
                        className="filter-btn"
                        aria-pressed={unreadOnly}
                        onClick={() => setUnreadOnly((prev) => !prev)}
                    >
                        {t('notif.unreadOnly')}
                    </button>
                    <button type="button" className="notif-markall" onClick={() => void handleMarkAll()}>
                        {t('notif.markAll')}
                    </button>
                </div>

                <h1 className="page-title" id="notifPageTitle" style={{ marginBottom: 18 }}>
                    {t('notif.title')}
                </h1>

                <section className="panel">
                    {shown.length === 0 ? (
                        <p className="notif-empty">{t('notif.empty')}</p>
                    ) : (
                        <ul className="notif-list">
                            {shown.map((n) => (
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
                                            <span className="notif-time">{formatDateTime(n.created_at, lang)}</span>
                                        </span>
                                        <span className="notif-dot" aria-hidden="true" />
                                    </button>
                                </li>
                            ))}
                        </ul>
                    )}
                </section>
            </section>
        </AppShell>
    );
}
