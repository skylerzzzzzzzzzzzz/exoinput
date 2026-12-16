import GLib from 'gi://GLib';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const FILE = `${GLib.getenv('XDG_RUNTIME_DIR')}/exoinput-focus.json`;

export default class XmbcFocus extends Extension {
    enable() {
        this._id = global.display.connect('notify::focus-window', () => this._write());
        this._write();
    }

    disable() {
        global.display.disconnect(this._id);
    }

    _write() {
        const w = global.display.focus_window;
        const o = w ? {pid: w.get_pid(), title: w.get_title() ?? '', class: w.get_wm_class() ?? ''} : null;
        GLib.file_set_contents(FILE, JSON.stringify(o));
    }
}
