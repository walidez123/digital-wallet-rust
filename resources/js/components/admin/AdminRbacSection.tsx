import React, { useCallback, useEffect, useState } from 'react';
import { useAuth, useToast } from '../../context/AppProviders';
import { adminApi, ApiError } from '../../lib/api';
import type { Permission, Role, UserSummary } from '../../types/wallet';
import { Icon } from '../Icons';
import { Modal } from '../Modal';

export function AdminRbacSection() {
    const { hasPermission } = useAuth();
    const { showToast } = useToast();

    const [permissions, setPermissions] = useState<Permission[]>([]);
    const [roles, setRoles] = useState<Role[]>([]);
    const [staff, setStaff] = useState<UserSummary[]>([]);

    // Role modal (create or edit)
    const [roleModalOpen, setRoleModalOpen] = useState(false);
    const [editingRole, setEditingRole] = useState<Role | null>(null);
    const [roleSlug, setRoleSlug] = useState('');
    const [roleName, setRoleName] = useState('');
    const [roleDesc, setRoleDesc] = useState('');
    const [rolePerms, setRolePerms] = useState<string[]>([]);

    // Create staff modal
    const [staffModalOpen, setStaffModalOpen] = useState(false);
    const [stName, setStName] = useState('');
    const [stUser, setStUser] = useState('');
    const [stEmail, setStEmail] = useState('');
    const [stMobile, setStMobile] = useState('');
    const [stPass, setStPass] = useState('');
    const [stRoles, setStRoles] = useState<number[]>([]);

    // Assign roles modal
    const [assignTarget, setAssignTarget] = useState<UserSummary | null>(null);
    const [assignRoleIds, setAssignRoleIds] = useState<number[]>([]);

    const loadAll = useCallback(async () => {
        try {
            const [pRes, rRes, sRes] = await Promise.all([
                hasPermission('roles.manage')
                    ? adminApi.permissions()
                    : Promise.resolve({ permissions: [] as Permission[] }),
                hasPermission('roles.manage') ? adminApi.roles() : Promise.resolve({ roles: [] as Role[] }),
                hasPermission('staff.manage') ? adminApi.staff() : Promise.resolve({ staff: [] as UserSummary[] }),
            ]);
            setPermissions(pRes.permissions);
            setRoles(rRes.roles);
            setStaff(sRes.staff);
        } catch (err) {
            if (err instanceof ApiError) {
                showToast(err.message, 'error');
            }
        }
    }, [hasPermission, showToast]);

    useEffect(() => {
        void loadAll();
    }, [loadAll]);

    const openCreateRole = () => {
        setEditingRole(null);
        setRoleSlug('');
        setRoleName('');
        setRoleDesc('');
        setRolePerms([]);
        setRoleModalOpen(true);
    };

    const openEditRole = (role: Role) => {
        setEditingRole(role);
        setRoleSlug(role.slug);
        setRoleName(role.name);
        setRoleDesc(role.description ?? '');
        setRolePerms(role.permissions?.map((p) => p.key) ?? []);
        setRoleModalOpen(true);
    };

    const togglePerm = (key: string) => {
        setRolePerms((prev) => (prev.includes(key) ? prev.filter((k) => k !== key) : [...prev, key]));
    };

    const handleSaveRole = async (e: React.FormEvent) => {
        e.preventDefault();
        try {
            if (editingRole) {
                await adminApi.updateRole(editingRole.id, {
                    name: roleName.trim(),
                    description: roleDesc.trim() || undefined,
                    permissions: rolePerms,
                });
                showToast(`Role ${editingRole.name} updated.`);
            } else {
                await adminApi.createRole({
                    slug: roleSlug.trim().toLowerCase(),
                    name: roleName.trim(),
                    description: roleDesc.trim() || undefined,
                    permissions: rolePerms,
                });
                showToast('Role created.');
            }
            setRoleModalOpen(false);
            await loadAll();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to save role.', 'error');
        }
    };

    const handleDeleteRole = async (role: Role) => {
        try {
            await adminApi.deleteRole(role.id);
            showToast(`Role ${role.name} deleted.`);
            await loadAll();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to delete role.', 'error');
        }
    };

    const handleCreateStaff = async (e: React.FormEvent) => {
        e.preventDefault();
        try {
            await adminApi.createStaff({
                name: stName.trim(),
                username: stUser.trim(),
                email: stEmail.trim(),
                mobile: stMobile.trim(),
                password: stPass,
                role_ids: stRoles,
            });
            showToast('Staff account created.');
            setStaffModalOpen(false);
            setStName('');
            setStUser('');
            setStEmail('');
            setStMobile('');
            setStPass('');
            setStRoles([]);
            await loadAll();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to create staff account.', 'error');
        }
    };

    const handleAssignRoles = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!assignTarget) {
            return;
        }
        try {
            await adminApi.assignStaffRoles(assignTarget.id, assignRoleIds);
            showToast(`Updated roles for @${assignTarget.username}.`);
            setAssignTarget(null);
            await loadAll();
        } catch (err) {
            showToast(err instanceof ApiError ? err.message : 'Unable to assign roles.', 'error');
        }
    };

    return (
        <>
            <header className="topbar" style={{ marginBottom: 4 }}>
                <div className="topbar-text">
                    <h1>Roles, Permissions & Staff</h1>
                    <p className="sub">Manage RBAC roles, permission scopes, and staff operator assignments.</p>
                </div>
                <button type="button" className="btn-ghost btn-sm" onClick={() => void loadAll()}>
                    <Icon name="refresh" />
                    <span>Refresh</span>
                </button>
            </header>

            <div className="layout-equal">
                {hasPermission('roles.manage') && (
                    <section className="panel">
                        <div className="panel-head">
                            <h2>Roles ({roles.length})</h2>
                            <button
                                type="button"
                                className="btn-primary btn-sm"
                                style={{ marginInlineStart: 'auto' }}
                                onClick={openCreateRole}
                            >
                                <Icon name="plus" />
                                <span>Create Role</span>
                            </button>
                        </div>
                        {roles.map((r) => (
                            <div className="sum-row" key={r.id}>
                                <div style={{ minWidth: 0 }}>
                                    <strong>{r.name}</strong> {r.is_system && <span className="dw-pill">System</span>}
                                    <div style={{ fontSize: '0.78rem', color: 'var(--muted)' }}>
                                        {r.slug} · {r.permissions?.map((p) => p.key).join(', ') || 'No permissions'}
                                    </div>
                                </div>
                                {r.slug !== 'super_admin' && (
                                    <div className="btn-row">
                                        <button
                                            type="button"
                                            className="btn-ghost btn-sm"
                                            onClick={() => openEditRole(r)}
                                        >
                                            Edit
                                        </button>
                                        {!r.is_system && (
                                            <button
                                                type="button"
                                                className="btn-danger btn-sm"
                                                style={{ width: 'auto' }}
                                                onClick={() => void handleDeleteRole(r)}
                                            >
                                                Delete
                                            </button>
                                        )}
                                    </div>
                                )}
                            </div>
                        ))}
                    </section>
                )}

                {hasPermission('staff.manage') && (
                    <section className="panel">
                        <div className="panel-head">
                            <h2>Staff Accounts ({staff.length})</h2>
                            <button
                                type="button"
                                className="btn-primary btn-sm"
                                style={{ marginInlineStart: 'auto' }}
                                onClick={() => setStaffModalOpen(true)}
                            >
                                <Icon name="plus" />
                                <span>Create Staff</span>
                            </button>
                        </div>
                        {staff.map((st) => (
                            <div className="sum-row" key={st.id}>
                                <div>
                                    <strong>{st.name}</strong>{' '}
                                    {st.is_super_admin && <span className="dw-pill">Super Admin</span>}
                                    <div style={{ fontSize: '0.78rem', color: 'var(--muted)' }}>
                                        @{st.username} · {st.email}
                                    </div>
                                </div>
                                {!st.is_super_admin && (
                                    <button
                                        type="button"
                                        className="btn-ghost btn-sm"
                                        onClick={() => {
                                            setAssignTarget(st);
                                            setAssignRoleIds([]);
                                        }}
                                    >
                                        Assign Roles
                                    </button>
                                )}
                            </div>
                        ))}
                    </section>
                )}
            </div>

            {/* Create/Edit Role Modal */}
            <Modal
                open={roleModalOpen}
                onClose={() => setRoleModalOpen(false)}
                title={editingRole ? `Edit Role — ${editingRole.name}` : 'Create Custom Role'}
            >
                <form onSubmit={(e) => void handleSaveRole(e)}>
                    {!editingRole && (
                        <div className="field">
                            <label htmlFor="roleSlug">Slug</label>
                            <input
                                id="roleSlug"
                                type="text"
                                placeholder="compliance_officer"
                                value={roleSlug}
                                onChange={(e) => setRoleSlug(e.target.value)}
                            />
                        </div>
                    )}
                    <div className="field">
                        <label htmlFor="roleName">Name</label>
                        <input
                            id="roleName"
                            type="text"
                            value={roleName}
                            onChange={(e) => setRoleName(e.target.value)}
                        />
                    </div>
                    <div className="field">
                        <label htmlFor="roleDesc">Description</label>
                        <input
                            id="roleDesc"
                            type="text"
                            value={roleDesc}
                            onChange={(e) => setRoleDesc(e.target.value)}
                        />
                    </div>
                    <div className="field">
                        <label>Permissions</label>
                        <div className="admin-perm-grid">
                            {permissions.map((p) => (
                                <label className="check-row" key={p.id}>
                                    <input
                                        type="checkbox"
                                        checked={rolePerms.includes(p.key)}
                                        onChange={() => togglePerm(p.key)}
                                    />
                                    <span>{p.key}</span>
                                </label>
                            ))}
                        </div>
                    </div>
                    <button type="submit" className="btn-primary">
                        Save Role
                    </button>
                </form>
            </Modal>

            {/* Create Staff Modal */}
            <Modal open={staffModalOpen} onClose={() => setStaffModalOpen(false)} title="Create Staff Account">
                <form onSubmit={(e) => void handleCreateStaff(e)}>
                    <div className="form-grid2">
                        <div className="field">
                            <label htmlFor="stName">Full name</label>
                            <input id="stName" type="text" value={stName} onChange={(e) => setStName(e.target.value)} />
                        </div>
                        <div className="field">
                            <label htmlFor="stUser">Username</label>
                            <input id="stUser" type="text" value={stUser} onChange={(e) => setStUser(e.target.value)} />
                        </div>
                    </div>
                    <div className="form-grid2">
                        <div className="field">
                            <label htmlFor="stEmail">Email</label>
                            <input
                                id="stEmail"
                                type="email"
                                value={stEmail}
                                onChange={(e) => setStEmail(e.target.value)}
                            />
                        </div>
                        <div className="field">
                            <label htmlFor="stMobile">Mobile (+...)</label>
                            <input
                                id="stMobile"
                                type="tel"
                                value={stMobile}
                                onChange={(e) => setStMobile(e.target.value)}
                            />
                        </div>
                    </div>
                    <div className="field">
                        <label htmlFor="stPass">Password</label>
                        <input id="stPass" type="password" value={stPass} onChange={(e) => setStPass(e.target.value)} />
                    </div>
                    <div className="field">
                        <label>Roles</label>
                        <div className="admin-perm-grid">
                            {roles
                                .filter((r) => r.slug !== 'super_admin')
                                .map((r) => (
                                    <label className="check-row" key={r.id}>
                                        <input
                                            type="checkbox"
                                            checked={stRoles.includes(r.id)}
                                            onChange={() =>
                                                setStRoles((prev) =>
                                                    prev.includes(r.id)
                                                        ? prev.filter((id) => id !== r.id)
                                                        : [...prev, r.id],
                                                )
                                            }
                                        />
                                        <span>{r.name}</span>
                                    </label>
                                ))}
                        </div>
                    </div>
                    <button type="submit" className="btn-primary">
                        Create Staff User
                    </button>
                </form>
            </Modal>

            {/* Assign Roles Modal */}
            <Modal
                open={Boolean(assignTarget)}
                onClose={() => setAssignTarget(null)}
                title={`Assign Roles — @${assignTarget?.username ?? ''}`}
            >
                <form onSubmit={(e) => void handleAssignRoles(e)}>
                    <p style={{ color: 'var(--muted)', fontSize: '0.84rem', marginBottom: 12 }}>
                        Select the roles that should apply to this staff account (replaces current role assignments).
                    </p>
                    <div className="admin-perm-grid" style={{ marginBottom: 16 }}>
                        {roles
                            .filter((r) => r.slug !== 'super_admin')
                            .map((r) => (
                                <label className="check-row" key={r.id}>
                                    <input
                                        type="checkbox"
                                        checked={assignRoleIds.includes(r.id)}
                                        onChange={() =>
                                            setAssignRoleIds((prev) =>
                                                prev.includes(r.id)
                                                    ? prev.filter((id) => id !== r.id)
                                                    : [...prev, r.id],
                                            )
                                        }
                                    />
                                    <span>{r.name}</span>
                                </label>
                            ))}
                    </div>
                    <button type="submit" className="btn-primary">
                        Save Role Assignments
                    </button>
                </form>
            </Modal>
        </>
    );
}
