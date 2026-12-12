import React, { useCallback, useEffect, useState } from 'react';
import { useAuth, usePreferences, useToast } from '../../context/AppProviders';
import { adminApi, ApiError } from '../../lib/api';
import { formatDateTime } from '../../lib/format';
import type { SupportTicket, SupportTicketDetail, TicketPriority, TicketStatus } from '../../types/wallet';
import { Icon } from '../Icons';

interface AdminSupportSectionProps {
    onChanged: () => void;
}

export function AdminSupportSection({ onChanged }: AdminSupportSectionProps) {
    const { user } = useAuth();
    const { lang } = usePreferences();
    const { showToast } = useToast();

    const [tickets, setTickets] = useState<SupportTicket[]>([]);
    const [statusFilter, setStatusFilter] = useState<TicketStatus | ''>('');
    const [priorityFilter, setPriorityFilter] = useState<TicketPriority | ''>('');
    const [detail, setDetail] = useState<SupportTicketDetail | null>(null);
    const [replyBody, setReplyBody] = useState('');
    const [isInternal, setIsInternal] = useState(false);
    const [attachment, setAttachment] = useState<File | null>(null);
    const [sending, setSending] = useState(false);

    const loadTickets = useCallback(async () => {
        try {
            const res = await adminApi.supportTickets({
                status: statusFilter,
                priority: priorityFilter,
            });
            setTickets(res.data);
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        }
    }, [statusFilter, priorityFilter, showToast]);

    useEffect(() => {
        void loadTickets();
    }, [loadTickets]);

    const openTicket = async (id: number) => {
        try {
            const res = await adminApi.showSupportTicket(id);
            setDetail(res.ticket);
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to open ticket.', 'error');
        }
    };

    const handleReply = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!detail || !replyBody.trim()) {
            return;
        }
        setSending(true);
        try {
            if (attachment) {
                const fd = new FormData();
                fd.append('body', replyBody.trim());
                fd.append('is_internal_note', String(isInternal));
                fd.append('attachment', attachment);
                await adminApi.replySupportTicket(detail.ticket.id, fd);
            } else {
                await adminApi.replySupportTicket(detail.ticket.id, {
                    body: replyBody.trim(),
                    is_internal_note: isInternal,
                });
            }
            setReplyBody('');
            setAttachment(null);
            await openTicket(detail.ticket.id);
            await loadTickets();
            onChanged();
            showToast(isInternal ? 'Internal note added.' : 'Reply sent to user.');
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to send reply.', 'error');
        } finally {
            setSending(false);
        }
    };

    const updateTicketField = async (patch: {
        status?: TicketStatus;
        priority?: TicketPriority;
        assigned_to_user_id?: number;
    }) => {
        if (!detail) {
            return;
        }
        try {
            const res = await adminApi.updateSupportTicket(detail.ticket.id, patch);
            setDetail({ ...detail, ticket: res.ticket });
            await loadTickets();
            onChanged();
            showToast('Ticket updated.');
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to update ticket.', 'error');
        }
    };

    return (
        <>
            <header className="topbar" style={{ marginBottom: 4 }}>
                <div className="topbar-text">
                    <h1>Support Desk</h1>
                    <p className="sub">
                        Moderate user tickets, leave internal staff notes, inspect attachments, and resolve issues.
                    </p>
                </div>
                <div className="topbar-actions">
                    <select
                        aria-label="Filter status"
                        value={statusFilter}
                        onChange={(e) => setStatusFilter(e.target.value as TicketStatus | '')}
                        style={{
                            padding: '8px 12px',
                            borderRadius: 'var(--btn-radius)',
                            border: '1px solid var(--line)',
                            background: 'var(--surface)',
                        }}
                    >
                        <option value="">All statuses</option>
                        {(['open', 'in_progress', 'waiting_on_user', 'resolved', 'closed'] as const).map((s) => (
                            <option key={s} value={s}>
                                {s}
                            </option>
                        ))}
                    </select>
                    <select
                        aria-label="Filter priority"
                        value={priorityFilter}
                        onChange={(e) => setPriorityFilter(e.target.value as TicketPriority | '')}
                        style={{
                            padding: '8px 12px',
                            borderRadius: 'var(--btn-radius)',
                            border: '1px solid var(--line)',
                            background: 'var(--surface)',
                        }}
                    >
                        <option value="">All priorities</option>
                        {(['low', 'normal', 'high', 'urgent'] as const).map((p) => (
                            <option key={p} value={p}>
                                {p}
                            </option>
                        ))}
                    </select>
                </div>
            </header>

            <div className="layout-equal">
                <section className="panel">
                    <div className="panel-head">
                        <h2>Ticket Queue ({tickets.length})</h2>
                    </div>
                    {tickets.length === 0 ? (
                        <p className="tx-empty">No tickets match the filter.</p>
                    ) : (
                        tickets.map((tk) => (
                            <button
                                key={tk.id}
                                type="button"
                                className="mini-card"
                                aria-pressed={detail?.ticket.id === tk.id}
                                onClick={() => void openTicket(tk.id)}
                            >
                                <span>
                                    <strong>{tk.subject}</strong>
                                    <small>
                                        {tk.ticket_number} · User #{tk.user_id} · {tk.priority}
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
                    {detail ? (
                        <>
                            <div className="panel-head">
                                <div>
                                    <h2>{detail.ticket.subject}</h2>
                                    <small style={{ color: 'var(--muted)' }}>
                                        {detail.ticket.ticket_number} · User #{detail.ticket.user_id}
                                    </small>
                                </div>
                            </div>

                            <div className="btn-row" style={{ marginBottom: 14 }}>
                                <select
                                    aria-label="Ticket status"
                                    value={detail.ticket.status}
                                    onChange={(e) => void updateTicketField({ status: e.target.value as TicketStatus })}
                                    style={{
                                        padding: '7px 10px',
                                        borderRadius: 10,
                                        border: '1px solid var(--line)',
                                        background: 'var(--surface-2)',
                                    }}
                                >
                                    {(['open', 'in_progress', 'waiting_on_user', 'resolved', 'closed'] as const).map(
                                        (st) => (
                                            <option key={st} value={st}>
                                                {st}
                                            </option>
                                        ),
                                    )}
                                </select>
                                <select
                                    aria-label="Ticket priority"
                                    value={detail.ticket.priority}
                                    onChange={(e) =>
                                        void updateTicketField({ priority: e.target.value as TicketPriority })
                                    }
                                    style={{
                                        padding: '7px 10px',
                                        borderRadius: 10,
                                        border: '1px solid var(--line)',
                                        background: 'var(--surface-2)',
                                    }}
                                >
                                    {(['low', 'normal', 'high', 'urgent'] as const).map((pr) => (
                                        <option key={pr} value={pr}>
                                            {pr}
                                        </option>
                                    ))}
                                </select>
                                {user && detail.ticket.assigned_to_user_id !== user.id && (
                                    <button
                                        type="button"
                                        className="btn-ghost btn-sm"
                                        onClick={() => void updateTicketField({ assigned_to_user_id: user.id })}
                                    >
                                        Assign to me
                                    </button>
                                )}
                            </div>

                            <div className="chat-messages" style={{ marginBottom: 14 }}>
                                {detail.messages.map((m) => (
                                    <div
                                        key={m.id}
                                        className={`chat-bubble${
                                            m.is_internal_note
                                                ? ' chat-bubble--system'
                                                : m.is_staff
                                                  ? ' chat-bubble--mine'
                                                  : ''
                                        }`}
                                    >
                                        <div style={{ fontSize: '0.75rem', fontWeight: 700, marginBottom: 4 }}>
                                            {m.is_internal_note
                                                ? 'Internal Staff Note'
                                                : m.is_staff
                                                  ? 'Staff Reply'
                                                  : `User #${m.sender_user_id}`}
                                        </div>
                                        <div>{m.body}</div>
                                        {m.attachment_path && (
                                            <button
                                                type="button"
                                                className="btn-ghost btn-sm"
                                                style={{ marginTop: 8 }}
                                                onClick={() => void adminApi.downloadSupportAttachment(m.id)}
                                            >
                                                <Icon name="download" />
                                                <span>Attachment</span>
                                            </button>
                                        )}
                                        <span className="chat-meta">{formatDateTime(m.created_at, lang)}</span>
                                    </div>
                                ))}
                            </div>

                            <form onSubmit={(e) => void handleReply(e)}>
                                <div className="field">
                                    <textarea
                                        placeholder="Write a reply or internal note…"
                                        value={replyBody}
                                        onChange={(e) => setReplyBody(e.target.value)}
                                    />
                                </div>
                                <div className="field">
                                    <input
                                        type="file"
                                        accept=".png,.jpg,.jpeg,.webp,.pdf"
                                        onChange={(e) => setAttachment(e.target.files?.[0] ?? null)}
                                    />
                                </div>
                                <div className="auth-between">
                                    <label className="check-row">
                                        <input
                                            type="checkbox"
                                            checked={isInternal}
                                            onChange={(e) => setIsInternal(e.target.checked)}
                                        />
                                        <span>Internal note (hidden from user)</span>
                                    </label>
                                    <button type="submit" className="btn-primary btn-sm" disabled={sending}>
                                        Send
                                    </button>
                                </div>
                            </form>
                        </>
                    ) : (
                        <p className="tx-empty">Select a ticket from the queue to inspect or respond.</p>
                    )}
                </section>
            </div>
        </>
    );
}
