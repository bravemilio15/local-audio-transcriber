// Un clic en el ícono empieza o detiene la captura de la pestaña abierta.
const HOST = 'io.github.bravemilio15.transcriptor_local';
let port = null;
let tabId = null;

function show(on, title) {
  chrome.action.setBadgeBackgroundColor({ color: '#2F5F8A' });
  chrome.action.setBadgeText({ text: on ? 'on' : '' });
  chrome.action.setTitle({ title });
}

async function stop(title = 'Transcribir esta pestaña') {
  port?.disconnect();
  port = null;
  tabId = null;
  if (await chrome.offscreen.hasDocument()) await chrome.offscreen.closeDocument();
  show(false, title);
}

async function start(tab) {
  // Chrome exige pedirlo como respuesta directa al clic.
  const streamId = await chrome.tabCapture.getMediaStreamId({ targetTabId: tab.id });
  tabId = tab.id;
  const current = (port = chrome.runtime.connectNative(HOST));
  port.onMessage.addListener((m) => {
    if (m.op === 'accepted') listen(streamId);
    else if (m.op === 'rejected') stop(m.reason);
    else if (m.op === 'stop') stop();
  });
  port.onDisconnect.addListener(() => {
    const error = chrome.runtime.lastError;
    if (port === current) stop(error ? 'Abre Transcriptor local y conecta la extensión desde Ajustes' : undefined);
  });
  port.postMessage({ type: 'start', title: tab.title ?? '' });
  show(true, 'Detener la transcripción');
}

async function listen(streamId) {
  await chrome.offscreen.createDocument({
    url: 'offscreen.html',
    reasons: ['USER_MEDIA'],
    justification: 'Escuchar la pestaña elegida para transcribirla en este equipo.',
  });
  chrome.runtime.sendMessage({ to: 'offscreen', streamId });
}

chrome.action.onClicked.addListener(async (tab) => {
  if (port) return stop();
  try {
    await start(tab);
  } catch (e) {
    await stop(`No se puede escuchar esta pestaña: ${e.message}`);
  }
});

chrome.runtime.onMessage.addListener((m, sender) => {
  if (sender.id !== chrome.runtime.id || m.to !== 'background') return;
  if (m.audio) port?.postMessage({ type: 'audio', data: m.audio });
  else if (m.ended) stop();
});

chrome.tabs.onRemoved.addListener((id) => {
  if (id === tabId) stop();
});
