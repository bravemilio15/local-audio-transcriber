import '@fontsource-variable/atkinson-hyperlegible-next';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { mount } from 'svelte';
import './style.css';

// Fuera de la app, en el navegador, se usan datos de ejemplo para trabajar en el diseño.
if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)) await import('./lib/demo');

const { label } = getCurrentWindow();
const floating = label === 'bolita' || label === 'panel';
document.documentElement.classList.toggle('floating', floating);
const page = label === 'bolita' ? import('./floating/Floating.svelte') : label === 'panel' ? import('./floating/Panel.svelte') : import('./App.svelte');
mount((await page).default, { target: document.getElementById('app')! });
