import type { AppInfo } from './api';
import type { IconName } from '../parts/Icon.svelte';

const BROWSERS = ['msedge.exe', 'chrome.exe', 'brave.exe', 'opera.exe', 'firefox.exe'];

export const isBrowser = (a: AppInfo) => BROWSERS.includes(a.process.toLowerCase());

/** Icono para lo que no viene de un programa. */
export const iconOfSource = (source: string): IconName => (source === 'Archivo' ? 'file' : source === 'la pestaña' ? 'tab' : source === 'el micrófono' ? 'mic' : 'app');

/** Icono para un programa sin logo. */
export const iconOf = (a: AppInfo): IconName => (isBrowser(a) ? 'browser' : /discord|teams|zoom|whatsapp/i.test(a.process) ? 'headset' : 'app');
