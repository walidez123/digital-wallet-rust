import React, { useCallback, useEffect, useState } from 'react';
import { Head, Link } from '@inertiajs/react';
import { AppShell } from '../components/AppShell';
import { Icon } from '../components/Icons';
import { Modal } from '../components/Modal';
import { useAuth, usePreferences, useToast } from '../context/AppProviders';
import { ApiError, supportApi } from '../lib/api';
import { formatDateTime } from '../lib/format';
import type { SupportTicket, SupportTicketDetail, TicketCategory, TicketPriority } from '../types/wallet';

export default function Support() {
    const { user } = useAuth();
    const { lang, t } = usePreferences();
    const { showToast } = useToast();

    const [tickets, setTickets] = useState<SupportTicket[]>([]);
    const [selectedDetail, setSelectedDetail] = useState<SupportTicketDetail | null>(null);
    const [createOpen, setCreateOpen] = useState(false);

    const [subject, setSubject] = useState('');
    const [category, setCategory] = useState<TicketCategory>('account');
    const [priority, setPriority] = useState<TicketPriority>('normal');
    const [body, setBody] = useState('');
    const [attachment, setAttachment] = useState<File | null>(null);
    const [createError, setCreateError] = useState('');
    const [createBusy, setCreateBusy] = useState(false);

    const [replyBody, setReplyBody] = useState('');
    const [replyAttachment, setReplyAttachment] = useState<File | null>(null);
    const [replyBusy, setReplyBusy] = useState(false);

    const loadTickets = useCallback(async () => {
        if (!user || !user.email_verified) {
            return;
        }
        try {
            const res = await supportApi.tickets();
            setTickets(res.data);
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        }
    }, [user, showToast]);

    useEffect(() => {
        void loadTickets();
    }, [loadTickets]);

    const openTicket = async (id: number) => {
        try {
            const res = await supportApi.showTicket(id);
            setSelectedDetail(res.ticket);
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to load ticket.', 'error');
        }
    };

    const handleCreateTicket = async (e: React.FormEvent) => {
        e.preventDefault();
        setCreateError('');
        if (!subject.trim() || !body.trim()) {
            setCreateError('Subject and message are required.');
            return;
        }
        const fd = new FormData();
        fd.append('subject', subject.trim());
        fd.append('category', category);
        fd.append('priority', priority);
        fd.append('body', body.trim());
        if (attachment) {
            fd.append('attachment', attachment);
        }
        setCreateBusy(true);
        try {
            const res = await supportApi.createTicket(fd);
            setCreateOpen(false);
            setSubject('');
            setBody('');
            setAttachment(null);
            setSelectedDetail(res.ticket);
            showToast('Support ticket created.');
            await loadTickets();
        } catch (err) {
            setCreateError(err instanceof ApiError ? err.message : 'Unable to create ticket.');
        } finally {
            setCreateBusy(false);
        }
    };

    const handleReply = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!selectedDetail || !replyBody.trim()) {
            return;
        }
        const fd = new FormData();
        fd.append('body', replyBody.trim());
        if (replyAttachment) {
            fd.append('attachment', replyAttachment);
        }
        setReplyBusy(true);
        try {
            await supportApi.replyTicket(selectedDetail.ticket.id, fd);
            setReplyBody('');
            setReplyAttachment(null);
            await openTicket(selectedDetail.ticket.id);
            await loadTickets();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to send reply.', 'error');
        } finally {
            setReplyBusy(false);
        }
    };

    const handleCloseTicket = async (id: number) => {
        try {
            await supportApi.closeTicket(id);
            showToast('Ticket closed.');
            await openTicket(id);
            await loadTickets();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to close ticket.', 'error');
        }
    };

    return (
        <AppShell allowFrozen>
            <Head title={`${t('support.title')} — ${t('brand')}`} />
            <div className="page-head">
                <Link className="back-link" href="/">
                    <Icon name="arrow-left" />
                    <span>{t('common.backDashboard')}</span>
                </Link>
                <span className="spacer" />
                <button
                    type="button"
                    className="btn-primary btn-sm"
                    onClick={() => {
                        setCreateError('');
                        setCreateOpen(true);
                    }}
                >
                    <Icon name="plus" />
                    <span>{t('support.newTicket')}</span>
                </button>
            </div>

            <header className="topbar">
                <div className="topbar-text">
                    <h1>{t('support.title')}</h1>
                    <p className="sub">{t('support.sub')}</p>
                </div>
            </header>

            <div className="layout-equal">
                <section className="panel">
                    <div className="panel-head">
                        <h2>Tickets</h2>
                    </div>
                    {tickets.length === 0 ? (
                        <p className="tx-empty">{t('support.empty')}</p>
                    ) : (
                        tickets.map((tk) => (
                            <button
                                key={tk.id}
                                type="button"
                                className="mini-card"
                                aria-pressed={selectedDetail?.ticket.id === tk.id}
                                onClick={() => void openTicket(tk.id)}
                            >
                                <span>
                                    <strong>{tk.subject}</strong>
                                    <small>
                                        {tk.ticket_number} · {tk.category} · {tk.priority}
                                    </small>
                                </span>
                                <span className="dw-badge" style={{ marginInlineStart: 'auto' }}>
                                    {tk.status}
                                </span>
                            </button>
                        ))
                    )}
                </section>

                <section className="panel">
                    {selectedDetail ? (
                        <>
                            <div className="panel-head">
                                <div>
                                    <h2>{selectedDetail.ticket.subject}</h2>
                                    <small style={{ color: 'var(--muted)' }}>
                                        {selectedDetail.ticket.ticket_number} · {selectedDetail.ticket.status}
                                    </small>
                                </div>
                                {selectedDetail.ticket.status !== 'closed' && (
                                    <button
                                        type="button"
                                        className="btn-ghost btn-sm"
                                        style={{ marginInlineStart: 'auto' }}
                                        onClick={() => void handleCloseTicket(selectedDetail.ticket.id)}
                                    >
                                        {t('support.closeTicket')}
                                    </button>
                                )}
                            </div>

                            <div className="chat-messages" style={{ marginBottom: 14 }}>
                                {selectedDetail.messages.map((m) => (
                                    <div key={m.id} className={`chat-bubble${!m.is_staff ? ' chat-bubble--mine' : ''}`}>
                                        <div style={{ fontSize: '0.75rem', fontWeight: 700, marginBottom: 4 }}>
                                            {m.is_staff ? 'Support Team' : 'You'}
                                        </div>
                                        <div>{m.body}</div>
                                        {m.attachment_path && (
                                            <button
                                                type="button"
                                                className="btn-ghost btn-sm"
                                                style={{ marginTop: 8 }}
                                                onClick={() => void supportApi.downloadAttachment(m.id)}
                                            >
                                                <Icon name="download" />
                                                <span>{t('common.download')}</span>
                                            </button>
                                        )}
                                        <span className="chat-meta">{formatDateTime(m.created_at, lang)}</span>
                                    </div>
                                ))}
                            </div>

                            {selectedDetail.ticket.status !== 'closed' && (
                                <form onSubmit={(e) => void handleReply(e)} noValidate>
                                    <div className="field">
                                        <label htmlFor="replyBody">{t('support.reply')}</label>
                                        <textarea
                                            id="replyBody"
                                            value={replyBody}
                                            onChange={(e) => setReplyBody(e.target.value)}
                                        />
                                    </div>
                                    <div className="field">
                                        <label htmlFor="replyFile">{t('support.attachment')}</label>
                                        <input
                                            id="replyFile"
                                            type="file"
                                            accept=".png,.jpg,.jpeg,.webp,.pdf"
                                            onChange={(e) => setReplyAttachment(e.target.files?.[0] ?? null)}
                                        />
                                    </div>
                                    <button type="submit" className="btn-primary" disabled={replyBusy}>
                                        {replyBusy ? <span className="spinner" aria-hidden="true" /> : null}
                                        <span>{t('support.reply')}</span>
                                    </button>
                                </form>
                            )}
                        </>
                    ) : (
                        <p className="tx-empty">Select a ticket to view the conversation.</p>
                    )}
                </section>
            </div>

            <Modal open={createOpen} onClose={() => setCreateOpen(false)} title={t('support.newTicket')}>
                <form onSubmit={(e) => void handleCreateTicket(e)} noValidate>
                    {createError && (
                        <p className="form-error" role="alert">
                            {createError}
                        </p>
                    )}
                    <div className="field">
                        <label htmlFor="tkSub">{t('support.subject')}</label>
                        <input id="tkSub" type="text" value={subject} onChange={(e) => setSubject(e.target.value)} />
                    </div>
                    <div className="form-grid2">
                        <div className="field">
                            <label htmlFor="tkCat">{t('support.category')}</label>
                            <select
                                id="tkCat"
                                value={category}
                                onChange={(e) => setCategory(e.target.value as TicketCategory)}
                            >
                                {(
                                    [
                                        'deposit',
                                        'withdrawal',
                                        'transfer',
                                        'savings',
                                        'account',
                                        'security',
                                        'other',
                                    ] as const
                                ).map((c) => (
                                    <option key={c} value={c}>
                                        {c}
                                    </option>
                                ))}
                            </select>
                        </div>
                        <div className="field">
                            <label htmlFor="tkPri">{t('support.priority')}</label>
                            <select
                                id="tkPri"
                                value={priority}
                                onChange={(e) => setPriority(e.target.value as TicketPriority)}
                            >
                                {(['low', 'normal', 'high', 'urgent'] as const).map((p) => (
                                    <option key={p} value={p}>
                                        {p}
                                    </option>
                                ))}
                            </select>
                        </div>
                    </div>
                    <div className="field">
                        <label htmlFor="tkBody">{t('support.message')}</label>
                        <textarea id="tkBody" value={body} onChange={(e) => setBody(e.target.value)} />
                    </div>
                    <div className="field">
                        <label htmlFor="tkAtt">{t('support.attachment')}</label>
                        <input
                            id="tkAtt"
                            type="file"
                            accept=".png,.jpg,.jpeg,.webp,.pdf"
                            onChange={(e) => setAttachment(e.target.files?.[0] ?? null)}
                        />
                    </div>
                    <button type="submit" className="btn-primary" disabled={createBusy}>
                        {createBusy ? <span className="spinner" aria-hidden="true" /> : null}
                        <span>{t('common.submit')}</span>
                    </button>
                </form>
            </Modal>
        </AppShell>
    );
}
