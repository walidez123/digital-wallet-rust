import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

import { AppProviders } from './context/AppProviders';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#C8F169',
    },
    withApp: (app) => <AppProviders>{app}</AppProviders>,
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
