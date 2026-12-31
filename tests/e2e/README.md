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

En Windows la captura la prueba [`sound.py`](sound.py), con una tarjeta de sonido virtual: una ventana que suena desde un trozo de Edge, como WhatsApp, y otro programa sonando a la vez.

## Más pruebas en Linux

Usan un servidor de sonido propio, sin tocar el del equipo. Los paquetes están en [`ci.yml`](../../.github/workflows/ci.yml).

| Prueba | Qué recorre |
|---|---|
| `dbus-run-session -- python3 tests/e2e/sound_linux.py` | Escuchar una sola app y el micrófono con otra sonando |
| `dbus-run-session -- tests/e2e/ball_linux.sh` | La bolita y su panel en Wayland, con dos pantallas de distinta escala |
| `dbus-run-session -- tests/e2e/ball_linux.sh --x11` | Lo mismo en X11 |
| [`installed_linux.py`](installed_linux.py) | La app instalada desde el `.deb`, con el modelo ligero real. La ejecuta el flujo del instalador |
