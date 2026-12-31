import type { AppInfo } from './api';
import type { IconName } from '../parts/Icon.svelte';

const BROWSERS = ['msedge.exe', 'chrome.exe', 'brave.exe', 'opera.exe', 'firefox.exe'];

export const isBrowser = (a: AppInfo) => BROWSERS.includes(a.process.toLowerCase());

/** Icono para un programa sin logo. */
export const iconOf = (a: AppInfo): IconName => (isBrowser(a) ? 'browser' : /discord|teams|zoom|whatsapp/i.test(a.process) ? 'headset' : 'app');
