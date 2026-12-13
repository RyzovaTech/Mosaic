#!/usr/bin/env bash
set -euo pipefail
sudo apt-get update
sudo apt-get install -y pkg-config libxkbcommon-dev libxkbcommon-x11-0 libxkbcommon-x11-dev libwayland-dev libx11-dev libxcb1-dev libxcursor-dev libxrandr-dev libxi-dev libfontconfig1-dev libfreetype-dev libgl1-mesa-dev libegl1-mesa-dev libgtk-3-dev libasound2-dev libdbus-1-dev libvulkan1 mesa-vulkan-drivers qpdf poppler-utils clang cmake ffmpeg fonts-dejavu-core xvfb xauth openbox xclip python3-xlib imagemagick tesseract-ocr tesseract-ocr-eng python3-gi gir1.2-gtk-3.0 xdotool
xvfb-run -a true
command -v import tesseract xdotool xclip
/usr/bin/python3 -I -c 'import gi; gi.require_version("Gtk", "3.0"); from gi.repository import Gtk; assert Gtk.get_major_version() == 3'
