export type IconName =
    | 'wallet'
    | 'home'
    | 'chart'
    | 'card'
    | 'send'
    | 'receive'
    | 'plus'
    | 'bill'
    | 'search'
    | 'bell'
    | 'settings'
    | 'sun'
    | 'moon'
    | 'check'
    | 'palette'
    | 'close'
    | 'chevron'
    | 'arrow-left'
    | 'eye'
    | 'eye-off'
    | 'activity'
    | 'users'
    | 'lifebuoy'
    | 'shield'
    | 'download'
    | 'refresh'
    | 'trash'
    | 'lock'
    | 'fx';

export function Icon({ name, className = 'ic' }: { name: IconName; className?: string }) {
    switch (name) {
        case 'wallet':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M4 7a2 2 0 0 1 2-2h12a1 1 0 0 1 1 1v1" />
                    <path d="M3 7v11a2 2 0 0 0 2 2h15a1 1 0 0 0 1-1v-8a1 1 0 0 0-1-1H5a2 2 0 0 1-2-2Z" />
                    <circle cx="16.5" cy="15" r="1.3" fill="currentColor" stroke="none" />
                </svg>
            );
        case 'home':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="m4 11 8-7 8 7" />
                    <path d="M6 10v9a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1v-9" />
                    <path d="M10 20v-5h4v5" />
                </svg>
            );
        case 'chart':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M4 20V11" />
                    <path d="M10 20V5" />
                    <path d="M16 20v-6" />
                    <path d="M3 20h18" />
                </svg>
            );
        case 'card':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <rect x="3" y="5.5" width="18" height="13" rx="2" />
                    <path d="M3 10h18" />
                    <path d="M7 15h4" />
                </svg>
            );
        case 'send':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M7 17 17 7" />
                    <path d="M9 7h8v8" />
                </svg>
            );
        case 'receive':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="m7 7 10 10" />
                    <path d="M8 17h9V8" />
                </svg>
            );
        case 'plus':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <circle cx="12" cy="12" r="8.5" />
                    <path d="M12 8.5v7M8.5 12h7" />
                </svg>
            );
        case 'bill':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M6 3h12v18l-2-1.6L14 21l-2-1.6L10 21l-2-1.6L6 21Z" />
                    <path d="M9 8h6M9 12h6" />
                </svg>
            );
        case 'search':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <circle cx="11" cy="11" r="6.5" />
                    <path d="m20 20-4.2-4.2" />
                </svg>
            );
        case 'bell':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M6 16v-5a6 6 0 1 1 12 0v5l1.5 3h-15Z" />
                    <path d="M10 21a2.2 2.2 0 0 0 4 0" />
                </svg>
            );
        case 'settings':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M5 7h9M18 7h1M5 17h3M12 17h7" />
                    <circle cx="16" cy="7" r="2.2" />
                    <circle cx="10" cy="17" r="2.2" />
                </svg>
            );
        case 'sun':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <circle cx="12" cy="12" r="4" />
                    <path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M19.1 4.9l-1.4 1.4M6.3 17.7l-1.4 1.4" />
                </svg>
            );
        case 'moon':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M20 13.6A8.2 8.2 0 1 1 10.4 4 6.6 6.6 0 0 0 20 13.6Z" />
                </svg>
            );
        case 'check':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="m4.5 12.5 5 5L19.5 7" />
                </svg>
            );
        case 'palette':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M12 3a9 9 0 1 0 0 18c1.2 0 2-.9 2-2 0-.5-.2-.9-.5-1.3-.3-.4-.5-.8-.5-1.2 0-.8.7-1.5 1.5-1.5H17a4 4 0 0 0 4-4c0-4-4-8-9-8Z" />
                    <circle cx="7.5" cy="10.5" r="1.2" fill="currentColor" stroke="none" />
                    <circle cx="12" cy="7.5" r="1.2" fill="currentColor" stroke="none" />
                    <circle cx="16.5" cy="10.5" r="1.2" fill="currentColor" stroke="none" />
                </svg>
            );
        case 'close':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M6 6l12 12M18 6 6 18" />
                </svg>
            );
        case 'chevron':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="m6 9 6 6 6-6" />
                </svg>
            );
        case 'arrow-left':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M20 12H4" />
                    <path d="m10 6-6 6 6 6" />
                </svg>
            );
        case 'eye':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M2.5 12S6 4.5 12 4.5 21.5 12 21.5 12 18 19.5 12 19.5 2.5 12 2.5 12Z" />
                    <circle cx="12" cy="12" r="3" />
                </svg>
            );
        case 'eye-off':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="m4 4 16 16" />
                    <path d="M9.9 5.2A9.5 9.5 0 0 1 12 4.5c6 0 9.5 7.5 9.5 7.5a17.6 17.6 0 0 1-2.7 3.5M6.1 7.2A16.9 16.9 0 0 0 2.5 12S6 19.5 12 19.5c1.2 0 2.3-.3 3.4-.8" />
                </svg>
            );
        case 'activity':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M3 12h4l2.5-6 4 12L16 12h5" />
                </svg>
            );
        case 'users':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <circle cx="9" cy="8" r="3.5" />
                    <path d="M3 19a6 6 0 0 1 12 0" />
                    <path d="M16 5a3 3 0 0 1 0 6" />
                    <path d="M17.5 14a5 5 0 0 1 3.5 5" />
                </svg>
            );
        case 'lifebuoy':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <circle cx="12" cy="12" r="9" />
                    <circle cx="12" cy="12" r="4" />
                    <path d="m4.9 4.9 4.2 4.2M14.9 14.9l4.2 4.2M19.1 4.9l-4.2 4.2M9.1 14.9l-4.2 4.2" />
                </svg>
            );
        case 'shield':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M12 3 4 6.5v5.5c0 5 3.4 8.7 8 10 4.6-1.3 8-5 8-10V6.5L12 3Z" />
                </svg>
            );
        case 'download':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M12 4v11" />
                    <path d="m7 11 5 5 5-5" />
                    <path d="M4 20h16" />
                </svg>
            );
        case 'refresh':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M20 6v5h-5" />
                    <path d="M4 18v-5h5" />
                    <path d="M20 11a8 8 0 0 0-14-4M4 13a8 8 0 0 0 14 4" />
                </svg>
            );
        case 'trash':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M4 7h16" />
                    <path d="M9 7V4h6v3" />
                    <path d="M6 7l1 13h10l1-13" />
                </svg>
            );
        case 'lock':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <rect x="5" y="11" width="14" height="9" rx="2" />
                    <path d="M8 11V7a4 4 0 0 1 8 0v4" />
                </svg>
            );
        case 'fx':
            return (
                <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M4 7h14l-3-3" />
                    <path d="M20 17H6l3 3" />
                </svg>
            );
    }
}
