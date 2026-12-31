// Chrome silencia la pestaña al capturarla: aquí se vuelve a oír y se copia a 16 kHz.
chrome.runtime.onMessage.addListener(async (m) => {
  if (m.to !== 'offscreen') return;
  const stream = await navigator.mediaDevices.getUserMedia({
    audio: { mandatory: { chromeMediaSource: 'tab', chromeMediaSourceId: m.streamId } },
  });
  stream.getAudioTracks()[0].addEventListener('ended', () => chrome.runtime.sendMessage({ to: 'background', ended: true }));

  const speakers = new AudioContext();
  speakers.createMediaStreamSource(stream).connect(speakers.destination);

  const context = new AudioContext({ sampleRate: 16000 });
  await context.audioWorklet.addModule('worklet.js');
  const node = new AudioWorkletNode(context, 'pcm', { numberOfOutputs: 0, channelCount: 1, channelCountMode: 'explicit' });
  node.port.onmessage = ({ data }) => {
    let text = '';
    for (const byte of new Uint8Array(data)) text += String.fromCharCode(byte);
    chrome.runtime.sendMessage({ to: 'background', audio: btoa(text) });
  };
  context.createMediaStreamSource(stream).connect(node);
});
