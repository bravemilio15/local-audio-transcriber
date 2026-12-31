import '@fontsource-variable/atkinson-hyperlegible-next';
import { mount } from 'svelte';
import App from './App.svelte';
import './style.css';

// Fuera de la app, en el navegador, se usan datos de ejemplo para trabajar en el diseño.
if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)) await import('./lib/demo');

mount(App, { target: document.getElementById('app')! });
