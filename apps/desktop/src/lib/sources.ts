import type { AppInfo } from './api';
import type { IconName } from '../parts/Icon.svelte';

const BROWSERS = ['msedge', 'chrome', 'chromium', 'brave', 'opera', 'vivaldi-bin', 'firefox', 'firefox-bin'];

export const isBrowser = (a: AppInfo) => BROWSERS.includes(a.process.toLowerCase().replace(/\.exe$/, ''));

/** Icono para lo que no viene de un programa. */
export const iconOfSource = (source: string): IconName => (source === 'Archivo' ? 'file' : source === 'la pestaña' ? 'tab' : source === 'el micrófono' ? 'mic' : 'app');

/** Icono para un programa sin logo. */
export const iconOf = (a: AppInfo): IconName => (isBrowser(a) ? 'browser' : /discord|vesktop|teams|zoom|whatsapp|zapzap|telegram|slack|signal/i.test(a.process) ? 'headset' : 'app');
