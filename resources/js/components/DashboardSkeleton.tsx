import { usePreferences } from '../context/AppProviders';

export function DashboardSkeleton() {
    const { t } = usePreferences();

    return (
        <div className="skeleton-wrap" aria-busy="true" aria-live="polite">
            <div className="sk-status">
                <span className="spinner lg" />
                <span>{t('loading.app')}</span>
            </div>
            <div className="sk-hero-row">
                <div className="sk sk-card">
                    <div className="sk-line sk" style={{ width: '38%' }} />
                    <div className="sk-line sk" style={{ width: '24%', height: 22 }} />
                    <div className="sk-line sk" style={{ width: '56%', height: 34 }} />
                    <div className="sk-line sk" style={{ width: '72%' }} />
                </div>
                <div className="sk-panel">
                    <div className="sk-line sk" style={{ width: '44%' }} />
                    <div className="sk-line sk" style={{ height: 64 }} />
                    <div className="sk-line sk" style={{ height: 44 }} />
                </div>
            </div>
            <div className="sk-row">
                <div className="sk-panel">
                    <div className="sk-line sk" style={{ width: '40%' }} />
                    <div className="sk-line sk" style={{ height: 150 }} />
                    <div className="sk-line sk" style={{ height: 48 }} />
                    <div className="sk-line sk" style={{ height: 48 }} />
                </div>
                <div className="sk-panel">
                    <div className="sk-line sk" style={{ width: '40%' }} />
                    <div className="sk-line sk" style={{ height: 44 }} />
                    <div className="sk-line sk" style={{ height: 44 }} />
                    <div className="sk-line sk" style={{ height: 52 }} />
                </div>
            </div>
        </div>
    );
}
