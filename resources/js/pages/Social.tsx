import React, { useCallback, useEffect, useState } from 'react';
import { Head, Link } from '@inertiajs/react';
import { AppShell } from '../components/AppShell';
import { Icon } from '../components/Icons';
import { Modal } from '../components/Modal';
import { useAuth, usePreferences, useToast } from '../context/AppProviders';
import { ApiError, ledgerApi, newIdempotencyKey, socialApi } from '../lib/api';
import { formatDateTime, formatMinor, getInitials, getMinorDigits, parseToMinor } from '../lib/format';
import type { ChatMessage, ConversationView, FriendRequestView, FriendView, PaymentRequest } from '../types/wallet';

type SocialTab = 'chat' | 'friends' | 'requests';

export default function Social() {
    const { user, currenciesMap } = useAuth();
    const { lang, t } = usePreferences();
    const { showToast } = useToast();

    const [tab, setTab] = useState<SocialTab>('chat');
    const [friends, setFriends] = useState<FriendView[]>([]);
    const [incomingReq, setIncomingReq] = useState<FriendRequestView[]>([]);
    const [outgoingReq, setOutgoingReq] = useState<FriendRequestView[]>([]);
    const [conversations, setConversations] = useState<ConversationView[]>([]);
    const [paymentRequests, setPaymentRequests] = useState<PaymentRequest[]>([]);

    const [activeConv, setActiveConv] = useState<ConversationView | null>(null);
    const [messages, setMessages] = useState<ChatMessage[]>([]);
    const [messageText, setMessageText] = useState('');
    const [friendIdentifier, setFriendIdentifier] = useState('');

    // Create payment request modal
    const [reqModalOpen, setReqModalOpen] = useState(false);
    const [reqAmount, setReqAmount] = useState('');
    const [reqNote, setReqNote] = useState('');
    const [reqError, setReqError] = useState('');

    // Pay payment request modal
    const [payTarget, setPayTarget] = useState<PaymentRequest | null>(null);
    const [payPin, setPayPin] = useState('');
    const [payError, setPayError] = useState('');
    const [payBusy, setPayBusy] = useState(false);

    const userCurrency = user?.default_currency ?? 'USD';
    const userDigits = getMinorDigits(userCurrency, currenciesMap);
    const isFrozen = user?.status === 'frozen';

    const loadAll = useCallback(async () => {
        if (!user || !user.email_verified) {
            return;
        }
        try {
            const [fRes, frRes, cRes, prRes] = await Promise.all([
                socialApi.friends(),
                socialApi.friendRequests(),
                socialApi.conversations(),
                socialApi.paymentRequests(),
            ]);
            setFriends(fRes.friends);
            setIncomingReq(frRes.incoming);
            setOutgoingReq(frRes.outgoing);
            setConversations(cRes.conversations);
            setPaymentRequests(prRes.data);
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        }
    }, [user, showToast]);

    useEffect(() => {
        void loadAll();
    }, [loadAll]);

    const openConversation = useCallback(
        async (conv: ConversationView) => {
            setActiveConv(conv);
            setTab('chat');
            try {
                const res = await socialApi.messages(conv.conversation.id);
                setMessages([...res.data].reverse());
                if (conv.unread_count > 0) {
                    await socialApi.markConversationRead(conv.conversation.id);
                    setConversations((prev) =>
                        prev.map((c) => (c.conversation.id === conv.conversation.id ? { ...c, unread_count: 0 } : c)),
                    );
                }
            } catch (err) {
                if (err instanceof ApiError) {
                    showToast(err.message, 'error');
                }
            }
        },
        [showToast],
    );

    const handleSendFriendRequest = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!friendIdentifier.trim()) {
            return;
        }
        try {
            await socialApi.sendFriendRequest(friendIdentifier.trim());
            showToast('Friend request sent.');
            setFriendIdentifier('');
            await loadAll();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to send friend request.', 'error');
        }
    };

    const handleSendMessage = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!activeConv || !messageText.trim()) {
            return;
        }
        try {
            const res = await socialApi.sendMessage(activeConv.conversation.id, messageText.trim());
            setMessages((prev) => [...prev, res.message]);
            setMessageText('');
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to send message.', 'error');
        }
    };

    const handleCreatePaymentRequest = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!activeConv) {
            return;
        }
        setReqError('');
        const minor = parseToMinor(reqAmount, userDigits);
        if (!minor) {
            setReqError('Enter a valid amount.');
            return;
        }
        try {
            const res = await socialApi.createPaymentRequest(activeConv.conversation.id, {
                amount_minor: minor,
                note: reqNote.trim() || undefined,
                expires_in_hours: 72,
            });
            setMessages((prev) => [...prev, res.message]);
            setReqModalOpen(false);
            setReqAmount('');
            setReqNote('');
            showToast('Payment request sent.');
            await loadAll();
        } catch (err) {
            setReqError(err instanceof ApiError ? err.message : 'Unable to create payment request.');
        }
    };

    const handlePayRequest = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!payTarget) {
            return;
        }
        setPayError('');
        if (!payPin.trim()) {
            setPayError('Transaction PIN is required.');
            return;
        }
        setPayBusy(true);
        try {
            let expectedRate: string | number | undefined;
            if (payTarget.currency !== userCurrency) {
                const fx = await ledgerApi.quoteFx(userCurrency, payTarget.currency, payTarget.amount_minor);
                expectedRate = fx.quote.effective_rate;
            }
            await socialApi.payPaymentRequest(payTarget.id, {
                pin: payPin.trim(),
                idempotency_key: newIdempotencyKey(),
                expected_rate: expectedRate,
            });
            showToast('Payment request paid.');
            setPayTarget(null);
            setPayPin('');
            await loadAll();
            if (activeConv) {
                await openConversation(activeConv);
            }
        } catch (err) {
            setPayError(err instanceof ApiError ? err.message : 'Unable to pay request.');
        } finally {
            setPayBusy(false);
        }
    };

    return (
        <AppShell>
            <Head title={`${t('social.title')} — ${t('brand')}`} />
            <div className="page-head">
                <Link className="back-link" href="/">
                    <Icon name="arrow-left" />
                    <span>{t('common.backDashboard')}</span>
                </Link>
                <span className="spacer" />
                <div className="dw-seg" role="tablist">
                    <button type="button" aria-pressed={tab === 'chat'} onClick={() => setTab('chat')}>
                        {t('social.tabChat')}
                    </button>
                    <button type="button" aria-pressed={tab === 'friends'} onClick={() => setTab('friends')}>
                        {t('social.tabFriends')} ({friends.length})
                    </button>
                    <button type="button" aria-pressed={tab === 'requests'} onClick={() => setTab('requests')}>
                        {t('social.tabRequests')} ({paymentRequests.length})
                    </button>
                </div>
            </div>

            <header className="topbar">
                <div className="topbar-text">
                    <h1>{t('social.title')}</h1>
                    <p className="sub">{t('social.sub')}</p>
                </div>
            </header>

            {tab === 'chat' && (
                <div className="chat-shell">
                    <aside className="panel">
                        <div className="panel-head">
                            <h2>{t('social.conversations')}</h2>
                        </div>
                        {conversations.length === 0 ? (
                            <p className="tx-empty">Accept a friend request to start chatting.</p>
                        ) : (
                            conversations.map((c) => (
                                <button
                                    key={c.conversation.id}
                                    type="button"
                                    className="mini-card"
                                    aria-pressed={activeConv?.conversation.id === c.conversation.id}
                                    onClick={() => void openConversation(c)}
                                >
                                    <span className="avatar" aria-hidden="true">
                                        {getInitials(c.peer.name)}
                                    </span>
                                    <span>
                                        <strong>{c.peer.name}</strong>
                                        <small dir="ltr">@{c.peer.username}</small>
                                    </span>
                                    {c.unread_count > 0 && <span className="dw-pill">{c.unread_count}</span>}
                                </button>
                            ))
                        )}
                    </aside>

                    <section className="panel" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                        {activeConv ? (
                            <>
                                <div className="panel-head" style={{ marginBottom: 4 }}>
                                    <div>
                                        <h2>{activeConv.peer.name}</h2>
                                        <small style={{ color: 'var(--muted)' }} dir="ltr">
                                            @{activeConv.peer.username} · {activeConv.peer.default_currency}
                                        </small>
                                    </div>
                                    <button
                                        type="button"
                                        className="btn-ghost btn-sm"
                                        style={{ marginInlineStart: 'auto' }}
                                        onClick={() => {
                                            setReqError('');
                                            setReqModalOpen(true);
                                        }}
                                    >
                                        <Icon name="plus" />
                                        <span>{t('social.requestPay')}</span>
                                    </button>
                                </div>

                                <div className="chat-messages">
                                    {messages.map((m) => {
                                        const mine = m.sender_user_id === user?.id;
                                        const sys = m.kind !== 'text';
                                        const linkedPr = m.payment_request_id
                                            ? paymentRequests.find((pr) => pr.id === m.payment_request_id)
                                            : undefined;
                                        return (
                                            <div
                                                key={m.id}
                                                className={`chat-bubble${
                                                    sys ? ' chat-bubble--system' : mine ? ' chat-bubble--mine' : ''
                                                }`}
                                            >
                                                <div>{m.body}</div>
                                                {linkedPr &&
                                                    linkedPr.status === 'pending' &&
                                                    linkedPr.payer_user_id === user?.id && (
                                                        <div className="btn-row" style={{ marginTop: 8 }}>
                                                            <button
                                                                type="button"
                                                                className="btn-primary btn-sm"
                                                                disabled={isFrozen}
                                                                onClick={() => {
                                                                    setPayTarget(linkedPr);
                                                                    setPayError('');
                                                                }}
                                                            >
                                                                {t('social.payNow')}
                                                            </button>
                                                            <button
                                                                type="button"
                                                                className="btn-ghost btn-sm"
                                                                onClick={() =>
                                                                    void socialApi
                                                                        .declinePaymentRequest(linkedPr.id)
                                                                        .then(() => loadAll())
                                                                }
                                                            >
                                                                {t('social.decline')}
                                                            </button>
                                                        </div>
                                                    )}
                                                <span className="chat-meta">{formatDateTime(m.created_at, lang)}</span>
                                            </div>
                                        );
                                    })}
                                </div>

                                <form
                                    onSubmit={(e) => void handleSendMessage(e)}
                                    style={{ display: 'flex', gap: 10, marginTop: 'auto' }}
                                >
                                    <input
                                        type="text"
                                        placeholder={t('social.typeMessage')}
                                        value={messageText}
                                        onChange={(e) => setMessageText(e.target.value)}
                                        style={{
                                            flex: 1,
                                            padding: '11px 14px',
                                            borderRadius: 'var(--radius-sm)',
                                            border: '1px solid var(--line)',
                                            background: 'var(--surface-2)',
                                        }}
                                    />
                                    <button type="submit" className="btn-primary btn-sm">
                                        {t('social.sendMsg')}
                                    </button>
                                </form>
                            </>
                        ) : (
                            <p className="tx-empty">{t('social.selectConv')}</p>
                        )}
                    </section>
                </div>
            )}

            {tab === 'friends' && (
                <div className="layout-equal">
                    <div className="col">
                        <section className="panel">
                            <div className="panel-head">
                                <h2>{t('social.addFriend')}</h2>
                            </div>
                            <form onSubmit={(e) => void handleSendFriendRequest(e)} className="btn-row">
                                <input
                                    type="text"
                                    placeholder={t('social.addFriendPh')}
                                    value={friendIdentifier}
                                    onChange={(e) => setFriendIdentifier(e.target.value)}
                                    style={{
                                        flex: 1,
                                        padding: '11px 14px',
                                        borderRadius: 'var(--radius-sm)',
                                        border: '1px solid var(--line)',
                                        background: 'var(--surface-2)',
                                    }}
                                />
                                <button type="submit" className="btn-primary btn-sm">
                                    {t('common.submit')}
                                </button>
                            </form>
                        </section>

                        <section className="panel">
                            <div className="panel-head">
                                <h2>{t('social.incomingRequests')}</h2>
                            </div>
                            {incomingReq.length === 0 ? (
                                <p className="tx-empty">{t('common.none')}</p>
                            ) : (
                                incomingReq.map((r) => (
                                    <div className="sum-row" key={r.friendship.id}>
                                        <div>
                                            <strong>{r.peer.name}</strong>
                                            <div style={{ fontSize: '0.8rem', color: 'var(--muted)' }} dir="ltr">
                                                @{r.peer.username}
                                            </div>
                                        </div>
                                        <div className="btn-row">
                                            <button
                                                type="button"
                                                className="btn-primary btn-sm"
                                                onClick={() =>
                                                    void socialApi.acceptFriendRequest(r.friendship.id).then(() => {
                                                        showToast('Friend request accepted.');
                                                        return loadAll();
                                                    })
                                                }
                                            >
                                                {t('social.accept')}
                                            </button>
                                            <button
                                                type="button"
                                                className="btn-ghost btn-sm"
                                                onClick={() =>
                                                    void socialApi
                                                        .declineFriendRequest(r.friendship.id)
                                                        .then(() => loadAll())
                                                }
                                            >
                                                {t('social.decline')}
                                            </button>
                                        </div>
                                    </div>
                                ))
                            )}
                            {outgoingReq.length > 0 && (
                                <>
                                    <h3 style={{ fontSize: '0.96rem', margin: '16px 0 8px' }}>
                                        {t('social.outgoingRequests')}
                                    </h3>
                                    {outgoingReq.map((r) => (
                                        <div className="sum-row" key={r.friendship.id}>
                                            <span>
                                                {r.peer.name} (@{r.peer.username})
                                            </span>
                                            <span className="dw-badge dw-badge--warn">pending</span>
                                        </div>
                                    ))}
                                </>
                            )}
                        </section>
                    </div>

                    <section className="panel">
                        <div className="panel-head">
                            <h2>{t('social.friendsList')}</h2>
                        </div>
                        {friends.length === 0 ? (
                            <p className="tx-empty">{t('common.none')}</p>
                        ) : (
                            friends.map((f) => (
                                <div className="sum-row" key={f.friendship_id}>
                                    <div>
                                        <strong>{f.peer.name}</strong>
                                        <div style={{ fontSize: '0.8rem', color: 'var(--muted)' }} dir="ltr">
                                            @{f.peer.username} · {f.peer.default_currency}
                                        </div>
                                    </div>
                                    <div className="btn-row">
                                        <button
                                            type="button"
                                            className="btn-ghost btn-sm"
                                            onClick={() => {
                                                const conv = conversations.find(
                                                    (c) => c.conversation.id === f.conversation_id,
                                                );
                                                if (conv) {
                                                    void openConversation(conv);
                                                }
                                            }}
                                        >
                                            {t('social.openChat')}
                                        </button>
                                        <button
                                            type="button"
                                            className="btn-ghost btn-sm"
                                            onClick={() => void socialApi.removeFriend(f.peer.id).then(() => loadAll())}
                                        >
                                            {t('social.remove')}
                                        </button>
                                        <button
                                            type="button"
                                            className="btn-danger btn-sm"
                                            style={{ width: 'auto' }}
                                            onClick={() => void socialApi.blockUser(f.peer.id).then(() => loadAll())}
                                        >
                                            {t('social.block')}
                                        </button>
                                    </div>
                                </div>
                            ))
                        )}
                    </section>
                </div>
            )}

            {tab === 'requests' && (
                <section className="panel">
                    <div className="panel-head">
                        <h2>{t('social.tabRequests')}</h2>
                    </div>
                    {paymentRequests.length === 0 ? (
                        <p className="tx-empty">{t('common.none')}</p>
                    ) : (
                        paymentRequests.map((pr) => {
                            const amPayer = pr.payer_user_id === user?.id;
                            const amRequester = pr.requester_user_id === user?.id;
                            return (
                                <div className="sum-row" key={pr.id}>
                                    <div>
                                        <strong>
                                            {formatMinor(pr.amount_minor, pr.currency, lang, currenciesMap)}
                                        </strong>
                                        <div style={{ fontSize: '0.8rem', color: 'var(--muted)' }}>
                                            {amPayer ? 'Incoming request to pay' : 'Outgoing request'}
                                            {pr.note ? ` · ${pr.note}` : ''} · {formatDateTime(pr.created_at, lang)}
                                        </div>
                                    </div>
                                    <div className="btn-row">
                                        <span className="dw-badge">{pr.status}</span>
                                        {pr.status === 'pending' && amPayer && (
                                            <>
                                                <button
                                                    type="button"
                                                    className="btn-primary btn-sm"
                                                    disabled={isFrozen}
                                                    onClick={() => {
                                                        setPayTarget(pr);
                                                        setPayError('');
                                                    }}
                                                >
                                                    {t('social.payNow')}
                                                </button>
                                                <button
                                                    type="button"
                                                    className="btn-ghost btn-sm"
                                                    onClick={() =>
                                                        void socialApi
                                                            .declinePaymentRequest(pr.id)
                                                            .then(() => loadAll())
                                                    }
                                                >
                                                    {t('social.decline')}
                                                </button>
                                            </>
                                        )}
                                        {pr.status === 'pending' && amRequester && (
                                            <button
                                                type="button"
                                                className="btn-ghost btn-sm"
                                                onClick={() =>
                                                    void socialApi.cancelPaymentRequest(pr.id).then(() => loadAll())
                                                }
                                            >
                                                {t('social.cancelReq')}
                                            </button>
                                        )}
                                    </div>
                                </div>
                            );
                        })
                    )}
                </section>
            )}

            {/* Create Payment Request Modal */}
            <Modal open={reqModalOpen} onClose={() => setReqModalOpen(false)} title={t('social.requestPay')}>
                <form onSubmit={(e) => void handleCreatePaymentRequest(e)} noValidate>
                    {reqError && (
                        <p className="form-error" role="alert">
                            {reqError}
                        </p>
                    )}
                    <div className="field">
                        <label htmlFor="reqAmt">{t('common.amount')}</label>
                        <div className="amount-wrap">
                            <input
                                id="reqAmt"
                                type="text"
                                inputMode="decimal"
                                placeholder="0.00"
                                value={reqAmount}
                                onChange={(e) => setReqAmount(e.target.value)}
                            />
                            <span className="cur">{userCurrency}</span>
                        </div>
                    </div>
                    <div className="field">
                        <label htmlFor="reqNote">
                            {t('common.note')} ({t('common.optional')})
                        </label>
                        <input id="reqNote" type="text" value={reqNote} onChange={(e) => setReqNote(e.target.value)} />
                    </div>
                    <button type="submit" className="btn-primary">
                        {t('common.submit')}
                    </button>
                </form>
            </Modal>

            {/* Pay Request Modal */}
            <Modal open={Boolean(payTarget)} onClose={() => setPayTarget(null)} title={t('social.payNow')}>
                {payTarget && (
                    <form onSubmit={(e) => void handlePayRequest(e)} noValidate>
                        {payError && (
                            <p className="form-error" role="alert">
                                {payError}
                            </p>
                        )}
                        <p style={{ marginBottom: 12 }}>
                            Amount:{' '}
                            <strong>
                                {formatMinor(payTarget.amount_minor, payTarget.currency, lang, currenciesMap)}
                            </strong>
                        </p>
                        <div className="field">
                            <label htmlFor="payPrPin">{t('common.pin')}</label>
                            <input
                                id="payPrPin"
                                type="password"
                                inputMode="numeric"
                                maxLength={6}
                                value={payPin}
                                onChange={(e) => setPayPin(e.target.value)}
                            />
                        </div>
                        <button type="submit" className="btn-primary" disabled={payBusy}>
                            {payBusy ? <span className="spinner" aria-hidden="true" /> : null}
                            <span>{t('social.payNow')}</span>
                        </button>
                    </form>
                )}
            </Modal>
        </AppShell>
    );
}
