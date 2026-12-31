#!/usr/bin/env bash
# Abre un escritorio sin pantalla y corre en él ball_linux.py: Sway o, con --x11, Openbox.
set -e
cd "$(dirname "$0")"
unset WAYLAND_DISPLAY GDK_BACKEND
trap 'kill $(jobs -p)' EXIT
if [ "$1" = --x11 ]; then
  Xvfb :78 -screen 0 1707x960x24 > /dev/null 2>&1 &
  sleep 1
  export DISPLAY=:78 XDG_CURRENT_DESKTOP=openbox XDG_RUNTIME_DIR=$(mktemp -d)
  openbox > /dev/null 2>&1 &
  echo -n x | gnome-keyring-daemon --unlock --components=secrets > /dev/null
  python3 ball_linux.py "$@"
  exit
fi
# Dentro de Xvfb, porque sin un mouse conectado Sway no se lo ofrece a las ventanas.
Xvfb :77 -screen 0 1600x1000x24 > /dev/null 2>&1 &
sleep 1
export XDG_RUNTIME_DIR=$(mktemp -d) WLR_BACKENDS=x11 WLR_X11_OUTPUTS=2 WLR_RENDERER=pixman DISPLAY=:77
export XDG_CURRENT_DESKTOP=sway
sway -c sway.conf 2> "$XDG_RUNTIME_DIR/sway.log" &
for _ in $(seq 50); do [ -s "$XDG_RUNTIME_DIR/display" ] && break; sleep 0.1; done
export SWAYSOCK=$(ls "$XDG_RUNTIME_DIR"/sway-ipc.*) WAYLAND_DISPLAY=wayland-1 DISPLAY=$(cat "$XDG_RUNTIME_DIR/display")
echo -n x | gnome-keyring-daemon --unlock --components=secrets > /dev/null
python3 ball_linux.py "$@"
