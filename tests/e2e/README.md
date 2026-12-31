# Prueba de extremo a extremo

Abre la app real, transcribe una nota de voz y recorre el historial. El motor es de mentira ([`fake_engine.py`](fake_engine.py)): no hacen falta los modelos ni una GPU, y se cae una vez para comprobar la recuperación.

Corre en Linux:

```bash
sudo apt install webkit2gtk-driver gnome-keyring dbus-x11 xvfb ffmpeg
cargo install tauri-driver --locked

(cd apps/desktop && npm ci && npm run build)
cargo build -p desktop --features custom-protocol
xvfb-run dbus-run-session -- bash -c 'echo -n x | gnome-keyring-daemon --unlock --components=secrets && python3 tests/e2e/run.py'
```

No cubre la captura de audio de Windows ni la calidad del texto.
