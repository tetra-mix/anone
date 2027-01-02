# What the disk image looks like when it is opened. For dmgbuild, see build.sh. The places are those in tauri.conf.json.
files = ["target/mac/anone.app"]
symlinks = {"Applications": "/Applications"}
icon_locations = {"anone.app": (180, 190), "Applications": (480, 190)}
background = "apps/desktop/src-tauri/installer/dmg.png"
window_rect = ((200, 120), (660, 420))
icon_size = 128
format = "UDZO"
