# Fixed internal GTK3 picker. Only stdout is a successful user selection.
import os
import sys
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk

def main():
    if len(sys.argv) != 2:
        return 2
    inbox = sys.argv[1]
    if not os.path.isabs(inbox) or not os.path.isdir(inbox):
        return 2
    dialog = Gtk.FileChooserDialog(
        title="Mosaic private Photo import",
        action=Gtk.FileChooserAction.OPEN,
    )
    dialog.add_buttons("_Cancel", Gtk.ResponseType.CANCEL,
                       "_Open", Gtk.ResponseType.OK)
    dialog.set_default_response(Gtk.ResponseType.OK)
    dialog.set_default_size(850, 550)
    dialog.set_local_only(True)
    dialog.set_select_multiple(False)
    photo_filter = Gtk.FileFilter()
    photo_filter.set_name("PhotoCraft (*.pcraft)")
    photo_filter.add_pattern("*.pcraft")
    dialog.add_filter(photo_filter)
    dialog.set_filter(photo_filter)
    def folder_changed(chooser):
        folder = chooser.get_current_folder()
        if folder:
            print("MOSAIC_GTK_FOLDER_MATCH", int(folder == inbox),
                  file=sys.stderr, flush=True)
    dialog.connect("current-folder-changed", folder_changed)
    try:
        if not dialog.set_current_folder(inbox):
            print("MOSAIC_GTK_INITIAL_FOLDER_REFUSED", file=sys.stderr, flush=True)
            return 2
        response = dialog.run()
        if response in (Gtk.ResponseType.CANCEL, Gtk.ResponseType.DELETE_EVENT,
                        Gtk.ResponseType.CLOSE):
            return 1
        if response != Gtk.ResponseType.OK:
            return 2
        selected = dialog.get_filename()
        if not selected or "\n" in selected or "\r" in selected:
            return 2
        print(selected, flush=True)
        return 0
    finally:
        dialog.destroy()

if __name__ == "__main__":
    sys.exit(main())
