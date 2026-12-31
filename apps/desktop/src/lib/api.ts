import { invoke } from '@tauri-apps/api/core';

export type Track = 'main' | 'mic';
export type SessionState = 'recording' | 'done' | 'failed' | 'idle' | 'preparing' | 'finishing';

export interface Segment {
  id: number;
  track: Track;
  start_ms: number;
  end_ms: number;
  speaker: number | null;
  sound: string | null;
  text: string;
}
export interface SessionInfo {
  id: number;
  title: string;
  source: string;
  created: number;
  duration_ms: number;
  state: SessionState;
  has_audio: boolean;
  people: number;
  snippet: string | null;
}
export interface Settings {
  theme: 'system' | 'light' | 'dark';
  quality: 'auto' | 'large' | 'light';
  speakers: boolean;
  sounds: boolean;
  keepAudio: boolean;
  audioDays: number;
  mic: boolean;
  micId: string | null;
  background: boolean;
  ball: 'always' | 'recording' | 'off';
  ballOffered: boolean;
  ballPrivate: boolean;
  autostart: boolean;
  consent: boolean;
  recoveryShown: boolean;
}
export interface Active {
  title: string;
  source: string;
  mic: boolean;
  live: boolean;
  paused: boolean;
  muted: boolean;
  session: number | null;
}
export interface Models {
  usable: boolean;
  large: boolean;
  largeMissing: number;
  lightMissing: number;
  downloading: boolean;
}
export interface Boot {
  version: string;
  platform: string;
  locked: boolean;
  settings: Settings;
  models: Models;
  active: Active | null;
  unfinished: SessionInfo[];
}
export interface AppInfo {
  id: number;
  process: string;
  name: string;
  playing: boolean;
}
export interface Mic {
  id: string;
  name: string;
  default: boolean;
}
export interface Device {
  name: string | null;
  totalMb: number;
  freeMb: number;
  slow: boolean;
}
export interface Document {
  info: SessionInfo;
  segments: Segment[];
  /** Cuándo empieza cada palabra, en el orden de `segments`. */
  starts: number[][];
  names: [number, string][];
  /** El archivo del que salió, si sigue en su lugar. */
  original: { name: string; video: boolean } | null;
}
export interface Failure {
  code: 'micBlocked' | 'diskFull' | 'engine' | 'other';
  message: string;
}

export type NoticeKind = 'silent' | 'soundBack' | 'engineRestarting' | 'engineBack' | 'micLost' | 'lowDisk' | 'lowMemory' | 'slowDevice';
export type Step = 'text' | 'speakers' | 'sounds' | 'saving';
export type Progress =
  | { type: 'started'; session: number; totalMs: number | null }
  | { type: 'level'; level: number; mic: number; elapsedMs: number }
  | { type: 'lines'; segments: Segment[]; doneMs: number }
  | { type: 'notice'; notice: NoticeKind }
  | { type: 'step'; step: Step }
  | { type: 'finished'; session: number; state: SessionState; durationMs: number; people: number; message: string | null };

export interface Download {
  done: number;
  total: number;
  finished: boolean;
  error: string | null;
}

/** El nombre de una transcripción y lo que se puede descargar de ella. */
export interface About {
  title: string;
  audio: boolean;
  original: { extension: string; video: boolean } | null;
}

/** Lo que el panel de la bolita debe mostrar. */
export interface View {
  mode: 'menu' | 'choose' | 'session' | 'saved' | 'error';
  session: number | null;
  detail: string;
}

export const api = {
  boot: () => invoke<Boot>('boot'),
  unlock: (code: string) => invoke<void>('unlock', { code }),
  startOver: () => invoke<void>('start_over'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  device: () => invoke<Device>('device'),
  sources: () => invoke<{ apps: AppInfo[]; mics: Mic[] }>('sources'),
  logo: (source: AppInfo) => invoke<string | null>('app_logo', { source }),
  logos: () => invoke<Record<string, string>>('logos'),
  showMain: (document: number | null = null) => invoke<void>('show_main', { document }),
  takeGoto: () => invoke<number | null>('take_goto'),
  ballReady: () => invoke<void>('ball_ready'),
  ballIdle: (idle: boolean) => invoke<void>('ball_idle', { idle }),
  ballGrab: (x: number, y: number) => invoke<void>('ball_grab', { x, y }),
  ballDrop: (speed: number) => invoke<void>('ball_drop', { speed }),
  ballFree: () => invoke<void>('ball_free'),
  ballStick: () => invoke<void>('ball_stick'),
  ballHide: () => invoke<void>('ball_hide'),
  ballClick: (view: View) => invoke<void>('ball_click', { view }),
  panelView: () => invoke<View>('panel_view'),
  panelHeight: (height: number) => invoke<void>('panel_height', { height }),
  panelClose: () => invoke<void>('panel_close'),
  prepare: () => invoke<void>('prepare_model'),
  startApp: (source: AppInfo) => invoke<void>('start_app', { source }),
  startMicrophone: () => invoke<void>('start_microphone'),
  addFiles: (paths: string[]) => invoke<void>('add_files', { paths }),
  paste: () => invoke<number>('paste'),
  addAudio: (name: string, bytes: ArrayBuffer) => invoke<void>('add_audio', bytes, { headers: { name: encodeURIComponent(name) } }),
  queue: () => invoke<{ waiting: string[]; problem: string | null }>('queue_view'),
  clearQueue: () => invoke<void>('clear_queue'),
  control: (action: 'pause' | 'mute' | 'stop' | 'cancel') => invoke<void>('control', { action }),
  list: (search: string) => invoke<SessionInfo[]>('list', { search }),
  open: (id: number) => invoke<Document>('open', { id }),
  link: (id: number, path: string) => invoke<void>('link', { id, path }),
  rename: (id: number, title: string) => invoke<void>('rename', { id, title }),
  nameSpeaker: (id: number, speaker: number, name: string) => invoke<void>('name_speaker', { id, speaker, name }),
  mergeSpeakers: (id: number, from: number, into: number) => invoke<void>('merge_speakers', { id, from, into }),
  edit: (segment: number, text: string) => invoke<void>('edit', { segment, text }),
  trash: (id: number) => invoke<void>('trash', { id }),
  restore: (id: number) => invoke<void>('restore', { id }),
  eraseAll: () => invoke<void>('erase_all'),
  export: (id: number, path: string | null) => invoke<string>('export', { id, path }),
  about: (id: number) => invoke<About>('about', { id }),
  saveAudio: (id: number, path: string) => invoke<void>('save_audio', { id, path }),
  saveOriginal: (id: number, path: string) => invoke<void>('save_original', { id, path }),
  clip: (id: number, fromMs: number, lenMs: number) => invoke<ArrayBuffer>('clip', { id, fromMs, lenMs }),
  retry: (id: number) => invoke<void>('retry', { id }),
  keepUnfinished: (id: number) => invoke<void>('keep_unfinished', { id }),
  recoveryCode: () => invoke<string>('recovery_code'),
  saveRecoveryCode: (path: string) => invoke<void>('save_recovery_code', { path }),
  download: (large: boolean) => invoke<void>('download', { large }),
  cancelDownload: () => invoke<void>('cancel_download'),
  importModels: (folder: string) => invoke<number>('import_models', { folder }),
  installExtension: () => invoke<void>('install_extension'),
  openMicSettings: () => invoke<void>('open_mic_settings'),
  openReleases: () => invoke<void>('open_releases'),
  openCode: () => invoke<void>('open_code'),
};

export function failure(e: unknown): Failure {
  if (e && typeof e === 'object' && 'code' in e) return e as Failure;
  return { code: 'other', message: e instanceof Error ? e.message : String(e) };
}
