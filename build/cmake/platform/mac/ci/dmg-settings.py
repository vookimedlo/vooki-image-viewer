# Settings of the dmgbuild tool, "defines" are set by its -D arguments.

files = [(defines["app"], "VookiImageViewer.app")]  # noqa: F821
symlinks = {"Applications": "/Applications"}
icon = defines["icon"]  # noqa: F821
background = defines["background"]  # noqa: F821

format = "ULFO"
filesystem = "HFS+"

window_rect = ((100, 100), (685, 450))
icon_size = 64
text_size = 12
icon_locations = {
    "VookiImageViewer.app": (280, 130),
    "Applications": (580, 130),
}
