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

En Windows, [`installed.py`](installed.py) hace un recorrido parecido con la app ya instalada y el modelo ligero real. Lo ejecuta el flujo del instalador.

Ninguna de las dos cubre la captura de audio de otra app.
