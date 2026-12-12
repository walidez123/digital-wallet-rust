import { useCallback, useEffect, useMemo, useState } from 'react';
import { usePreferences, useToast } from '../../context/AppProviders';
import { adminApi, ApiError } from '../../lib/api';
import { formatDateTime } from '../../lib/format';
import type { AuditLog } from '../../types/wallet';
import { Icon } from '../Icons';
import { Modal } from '../Modal';

export function AdminAuditSection() {
    const { lang } = usePreferences();
    const { showToast } = useToast();

    const [logs, setLogs] = useState<AuditLog[]>([]);
    const [search, setSearch] = useState('');
    const [selectedLog, setSelectedLog] = useState<AuditLog | null>(null);

    const loadLogs = useCallback(async () => {
        try {
            const res = await adminApi.auditLogs();
            setLogs(res.data);
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        }
    }, [showToast]);

    useEffect(() => {
        void loadLogs();
    }, [loadLogs]);

    const filtered = useMemo(() => {
        const q = search.trim().toLowerCase();
        if (!q) {
            return logs;
        }
        return logs.filter((l) =>
            [l.action, String(l.actor_user_id ?? ''), l.target_type ?? '', l.target_id ?? '', l.ip_address ?? '']
                .join(' ')
                .toLowerCase()
                .includes(q),
        );
    }, [logs, search]);

    return (
        <>
            <header className="topbar" style={{ marginBottom: 4 }}>
                <div className="topbar-text">
                    <h1>Audit Logs</h1>
                    <p className="sub">Immutable record of administrative and financial state changes.</p>
                </div>
                <div className="topbar-actions">
                    <div className="searchbox">
                        <Icon name="search" />
                        <input
                            type="search"
                            placeholder="Filter action, actor, target…"
                            value={search}
                            onChange={(e) => setSearch(e.target.value)}
                        />
                    </div>
                    <button type="button" className="btn-ghost btn-sm" onClick={() => void loadLogs()}>
                        <Icon name="refresh" />
                        <span>Refresh</span>
                    </button>
                </div>
            </header>

            <section className="panel">
                {filtered.length === 0 ? (
                    <p className="tx-empty">No audit log entries match the filter.</p>
                ) : (
                    <div className="dw-table-wrap">
                        <table className="dw-table">
                            <thead>
                                <tr>
                                    <th>ID</th>
                                    <th>Action</th>
                                    <th>Actor</th>
                                    <th>Target</th>
                                    <th>IP</th>
                                    <th>Timestamp</th>
                                    <th>Payload</th>
                                </tr>
                            </thead>
                            <tbody>
                                {filtered.map((log) => (
                                    <tr key={log.id}>
                                        <td>#{log.id}</td>
                                        <td>
                                            <strong>{log.action}</strong>
                                        </td>
                                        <td>{log.actor_user_id ? `User #${log.actor_user_id}` : 'System'}</td>
                                        <td>
                                            {log.target_type ?? '—'} {log.target_id ? `#${log.target_id}` : ''}
                                        </td>
                                        <td style={{ fontSize: '0.8rem', color: 'var(--muted)' }}>
                                            {log.ip_address ?? '—'}
                                        </td>
                                        <td style={{ fontSize: '0.8rem', color: 'var(--muted)' }}>
                                            {formatDateTime(log.created_at, lang)}
                                        </td>
                                        <td>
                                            <button
                                                type="button"
                                                className="btn-ghost btn-sm"
                                                onClick={() => setSelectedLog(log)}
                                            >
                                                Inspect
                                            </button>
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}
            </section>

            <Modal
                open={Boolean(selectedLog)}
                onClose={() => setSelectedLog(null)}
                title={`Audit Log #${selectedLog?.id ?? ''} — ${selectedLog?.action ?? ''}`}
            >
                {selectedLog && (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                        <div>
                            <strong style={{ display: 'block', marginBottom: 6, fontSize: '0.84rem' }}>Before</strong>
                            <pre className="admin-json-pre">
                                {selectedLog.before_json ? JSON.stringify(selectedLog.before_json, null, 2) : 'null'}
                            </pre>
                        </div>
                        <div>
                            <strong style={{ display: 'block', marginBottom: 6, fontSize: '0.84rem' }}>After</strong>
                            <pre className="admin-json-pre">
                                {selectedLog.after_json ? JSON.stringify(selectedLog.after_json, null, 2) : 'null'}
                            </pre>
                        </div>
                    </div>
                )}
            </Modal>
        </>
    );
}
