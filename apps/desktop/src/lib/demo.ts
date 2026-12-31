// Datos de ejemplo para ver la interfaz en un navegador: npm run dev
// ?ver=vivo, ?ver=historial, etc. eligen la pantalla; ?tema=dark, el tema.
import { emit } from '@tauri-apps/api/event';
import { mockConvertFileSrc, mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import type { Boot, Progress, Segment, SessionInfo, Settings } from './api';

const query = new URLSearchParams(location.search);
const view = query.get('ver') ?? 'capturar';

const settings: Settings = {
  theme: (query.get('tema') as Settings['theme']) ?? 'light', quality: 'auto', speakers: true, sounds: true, keepAudio: true, audioDays: 30,
  mic: view === 'vivo', micId: null, background: true, ball: view === 'sugerencia' ? 'off' : 'always', ballOffered: false, ballPrivate: false, autostart: false, consent: view !== 'permiso', recoveryShown: true,
};
const now = Math.floor(Date.now() / 1000);
const session = (id: number, title: string, days: number, min: number, people: number, extra: Partial<SessionInfo> = {}): SessionInfo => ({
  id, title, source: 'Discord', created: now - days * 86_400, duration_ms: min * 60_000, state: 'done', has_audio: true, people, snippet: null, ...extra,
});
let sessions = view === 'vacio' ? [] : [
  session(1, 'Entrevista sobre software libre', 0, 84, 2),
  session(2, 'Nota de voz de WhatsApp', 1, 2, 1),
  session(3, 'Clase de redes, parte 1', 3, 125, 2, { state: 'failed' }),
  session(4, 'Reunión del lunes', 10, 48, 4),
];
let trashed: SessionInfo | undefined;
const phrases: [number | null, string][] = [
  [1, 'Hoy hablamos de cómo se sostiene un proyecto de software libre.'],
  [2, 'Gracias por la invitación. Es un tema del que se habla poco.'],
  [1, 'Empecemos por el principio: ¿cómo nació la idea?'],
  [null, ''],
  [2, 'De una necesidad propia. Queríamos algo que funcionara sin internet y no lo encontramos.'],
  [2, 'Al final decidimos publicar todo, hasta lo que salió mal.'],
];
const segments: Segment[] = phrases.map(([speaker, text], i) => ({ id: i + 1, track: 'main', start_ms: i * 6000, end_ms: i * 6000 + 4500, speaker, sound: speaker ? null : 'Música', text }));

const boot = (): Boot => ({
  version: '0.4.0', platform: 'windows', locked: view === 'cerrado', settings,
  models: { usable: view !== 'bienvenida', large: false, largeMissing: 2_352_361_856, lightMissing: 663_514_405, downloading: false },
  active: null, unfinished: view === 'pendiente' ? [sessions[2]!] : [],
});

const send = (p: Progress) => emit('progress', p);
let timers: number[] = [];
function live() {
  const lines = phrases.filter((p) => p[1]);
  void send({ type: 'started', session: 9, totalMs: null });
  timers.push(window.setInterval(() => void send({ type: 'level', level: Math.random() * 0.6, mic: 0, elapsedMs: performance.now() }), 100));
  lines.forEach(([, text], i) => timers.push(window.setTimeout(() => void send({ type: 'lines', doneMs: i * 6000, segments: [{ id: i + 1, track: i % 3 === 1 ? 'mic' : 'main', start_ms: i * 6000, end_ms: i * 6000 + 4500, speaker: null, sound: null, text }] }), 400 + i * 900)));
  if (view === 'aviso') timers.push(window.setTimeout(() => void send({ type: 'notice', notice: 'lowMemory' }), 900));
  if (view === 'error') timers.push(window.setTimeout(() => void send({ type: 'notice', notice: 'engineRestarting' }), 900));
}
function finish() {
  timers.forEach((t) => (clearInterval(t), clearTimeout(t)));
  timers = [];
  const wait = (ms: number, p: Progress) => setTimeout(() => void send(p), ms);
  wait(300, { type: 'step', step: 'speakers' });
  if (view === 'proceso') return;
  wait(1700, { type: 'step', step: 'sounds' });
  wait(2900, { type: 'step', step: 'saving' });
  wait(3500, { type: 'finished', session: 1, state: 'done', durationMs: 5_040_000, people: 2, message: null });
}

const answers: Record<string, (a: Record<string, unknown>) => unknown> = {
  boot,
  device: () => ({ name: 'NVIDIA GeForce RTX 5070 Laptop GPU', totalMb: 8151, freeMb: 5900, slow: false }),
  sources: () => ({
    apps: view === 'nada' ? [] : [{ id: 1, process: 'msedge.exe', name: 'Microsoft Edge', playing: true }, { id: 2, process: 'Discord.exe', name: 'Discord', playing: true }, { id: 3, process: 'steam.exe', name: 'Steam', playing: false }],
    mics: [{ id: 'a', name: 'Varios micrófonos (Intel Smart Sound)', default: true }, { id: 'b', name: 'Audífonos USB', default: false }],
  }),
  start_app: live,
  start_microphone: live,
  app_logo: () => null,
  logos: () => ({}),
  take_goto: () => null,
  ball_ready: () => void emit('look', { hover: query.has('encima'), held: false, hidden: false, stuck: false }),
  panel_view: () => ({ mode: query.get('modo') ?? 'choose', session: 1, detail: query.get('modo') === 'error' ? 'El motor se cerró varias veces.' : '12 minutos, 2 personas' }),
  add_files: () => void setTimeout(live, 50),
  paste: () => 0,
  queue_view: () => ({ waiting: view === 'espera' ? ['Nota de voz de WhatsApp', 'Clase de redes, parte 2', 'Entrevista', 'Reunión'] : [], problem: null }),
  control: ({ action }) => {
    if (action === 'stop') finish();
    else if (action === 'cancel') void emit('cancelled');
  },
  list: ({ search }) => sessions.filter((s) => s.title.toLowerCase().includes(String(search).toLowerCase())),
  open: ({ id }) => ({ info: { ...(sessions.find((s) => s.id === id) ?? sessions[0]!), duration_ms: 36_000, has_audio: view !== 'sin-audio', source: 'Archivo' }, segments, starts: segments.map(() => []), names: [[1, 'Emilio']], original: view === 'sin-audio' ? null : { name: 'Entrevista.mp4', video: view === 'video' } }),
  trash: ({ id }) => {
    trashed = sessions.find((s) => s.id === id);
    sessions = sessions.filter((s) => s.id !== id);
  },
  restore: () => {
    if (trashed) sessions = [...sessions, trashed].sort((a, b) => b.created - a.created);
  },
  erase_all: () => void (sessions = []),
  export: () => 'texto',
  about: ({ id }) => ({ title: sessions.find((s) => s.id === id)?.title ?? 'Brave', audio: true, original: { extension: 'mp4', video: true } }),
  rename: ({ id, title }) => void (sessions = sessions.map((s) => (s.id === id ? { ...s, title: String(title) } : s))),
  recovery_code: () => 'ABCD',
  download: () => {
    let done = 0;
    const timer = setInterval(() => {
      done += 90_000_000;
      const total = 2_880_000_000;
      void emit('download', { done: Math.min(done, total), total, finished: false, error: null });
      if (done > (view === 'bienvenida' ? total * 0.6 : total)) clearInterval(timer);
    }, 40);
  },
};

mockWindows(query.get('ventana') ?? 'main');
mockConvertFileSrc('windows');
mockIPC((cmd, args) => answers[cmd]?.((args ?? {}) as Record<string, unknown>), { shouldMockEvents: true });
