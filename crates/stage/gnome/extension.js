// Lets anone put its own windows where it wants, above the others, and tells it where other windows are. Not what they are called
// or show. An app can only move windows of its own.

import Gio from 'gi://Gio'
import GLib from 'gi://GLib'
import Meta from 'gi://Meta'
import Shell from 'gi://Shell'
import { Extension, InjectionManager } from 'resource:///org/gnome/shell/extensions/extension.js'
import { Workspace } from 'resource:///org/gnome/shell/ui/workspace.js'
import { WorkspaceThumbnail } from 'resource:///org/gnome/shell/ui/workspaceThumbnail.js'

const NAME = 'dev.tetra_mix.anone.Shell'
const PATH = '/dev/tetra_mix/anone/Shell'
const INTERFACE = `<node><interface name="${NAME}">
  <method name="Begin"/>
  <method name="Move">
    <arg type="s" name="title" direction="in"/><arg type="i" name="x" direction="in"/><arg type="i" name="y" direction="in"/>
  </method>
  <method name="Look">
    <arg type="i" name="x" direction="out"/><arg type="i" name="y" direction="out"/><arg type="u" name="idle" direction="out"/>
  </method>
  <signal name="Desk"><arg type="s" name="desk"/></signal>
  <signal name="Moved"><arg type="s" name="title"/><arg type="i" name="x"/><arg type="i" name="y"/></signal>
  <signal name="Dropped"><arg type="s" name="title"/></signal>
</interface></node>`

const at = ({ x, y, width, height }) => [x, y, width, height]

export default class AnoneExtension extends Extension {
  /** All of it or nothing. A GNOME that came after this may lack something, and then anone does without the extension. */
  enable() {
    try {
      this.start()
    } catch (error) {
      this.disable()
      throw error
    }
  }

  start() {
    /** By the name that an app has on the bus: its process, and where its windows go by their titles. */
    this.apps = new Map()
    /** What to let go of when a window is gone. */
    this.windows = new Map()
    this.signals = []
    this.held = null

    this.object = Gio.DBusExportedObject.wrapJSObject(INTERFACE, this)
    this.object.export(Gio.DBus.session, PATH)

    const on = (object, name, then) => this.signals.push([object, object.connect(name, then)])
    on(global.display, 'window-created', (_, window) => this.follow(window))
    on(global.display, 'restacked', () => this.tellSoon())
    on(global.display, 'workareas-changed', () => this.tellSoon())
    on(global.display, 'in-fullscreen-changed', () => {
      for (const window of this.windows.keys()) if (this.find(window)) this.order(window)
      this.tellSoon()
    })
    on(global.workspace_manager, 'active-workspace-changed', () => this.tellSoon())
    on(global.display, 'grab-op-begin', (_, window) => {
      this.held = window
    })
    on(global.display, 'grab-op-end', (_, window) => {
      this.held = null
      const mine = this.find(window)
      if (mine) this.send(mine.sender, 'Dropped', new GLib.Variant('(s)', [window.title]))
    })
    for (const actor of global.get_window_actors()) this.follow(actor.meta_window)
    this.hide()
    // Last, because anone takes the name as the sign that all of this works.
    this.name = Gio.DBus.session.own_name(NAME, Gio.BusNameOwnerFlags.NONE, null, null)
  }

  disable() {
    this.injections?.clear()
    this.injections = null
    for (const [object, id] of this.signals) object.disconnect(id)
    for (const [window, ids] of this.windows) for (const id of ids) window.disconnect(id)
    for (const { watch } of this.apps.values()) Gio.bus_unwatch_name(watch)
    for (const source of [this.soon, this.back]) if (source) GLib.source_remove(source)
    if (this.name) Gio.DBus.session.unown_name(this.name)
    this.object?.unexport()
    this.signals = this.windows = this.apps = this.object = this.name = this.held = this.soon = this.back = null
  }

  /** The mascots are no windows to the person. So they are not among the windows that one looks through. */
  hide() {
    const isOurs = (window) => Boolean(this.apps && this.find(window))
    this.injections = new InjectionManager()
    for (const kind of [Workspace, WorkspaceThumbnail]) {
      this.injections.overrideMethod(kind.prototype, '_isOverviewWindow', (before) => function (window) {
        return !isOurs(window.meta_window ?? window) && before.call(this, window)
      })
    }
    this.injections.overrideMethod(Meta.Display.prototype, 'get_tab_list', (before) => function (...all) {
      return before.apply(this, all).filter((window) => !isOurs(window))
    })
    this.injections.overrideMethod(Shell.App.prototype, 'get_windows', (before) => function () {
      return before.call(this).filter((window) => !isOurs(window))
    })
  }

  /** Who may move a window, and where it goes. */
  find(window) {
    if (!window) return null
    for (const [sender, app] of this.apps) {
      const place = app.pid === window.get_pid() && app.places.get(window.title)
      if (place) return { sender, place }
    }
    return null
  }

  app(sender) {
    const known = this.apps.get(sender)
    if (known) return known
    const [pid] = Gio.DBus.session.call_sync(
      'org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'GetConnectionUnixProcessID',
      new GLib.Variant('(s)', [sender]), null, Gio.DBusCallFlags.NONE, 1000, null,
    ).deepUnpack()
    const gone = () => this.apps?.delete(sender)
    const watch = Gio.bus_watch_name(Gio.BusType.SESSION, sender, Gio.BusNameWatcherFlags.NONE, null, () => {
      Gio.bus_unwatch_name(watch)
      gone()
    })
    const app = { pid, places: new Map(), watch }
    this.apps.set(sender, app)
    return app
  }

  BeginAsync(_, call) {
    this.app(call.get_sender())
    call.return_value(null)
    this.tellSoon()
  }

  MoveAsync([title, x, y], call) {
    const app = this.app(call.get_sender())
    const isNew = !app.places.has(title)
    app.places.set(title, { x, y })
    call.return_value(null)
    for (const window of this.windows.keys()) {
      if (window.title === title && window.get_pid() === app.pid) this.put(window, { x, y }, isNew)
    }
  }

  Look() {
    const [x, y] = global.get_pointer()
    return [x, y, global.backend.get_core_idle_monitor().get_idletime()]
  }

  put(window, { x, y }, isNew) {
    if (window === this.held) return
    if (isNew) {
      this.order(window)
      window.stick()
    }
    window.move_frame(true, x, y)
  }

  /** Above all windows, but behind one that fills the screen, as a film or slides do. */
  order(window) {
    if (global.display.get_monitor_in_fullscreen(window.get_monitor())) {
      window.unmake_above()
      window.lower()
    } else {
      window.make_above()
    }
  }

  follow(window) {
    if (!window || this.windows.has(window)) return
    const on = (name, then) => window.connect(name, then)
    const settle = () => {
      const mine = this.find(window)
      if (mine) this.put(window, mine.place, true)
      this.tellSoon()
    }
    this.windows.set(window, [
      on('shown', settle),
      on('notify::title', settle),
      on('position-changed', () => {
        const mine = this.find(window)
        if (!mine) {
          this.tellSoon()
        } else if (window === this.held) {
          const { x, y } = window.get_frame_rect()
          Object.assign(mine.place, { x, y })
          this.send(mine.sender, 'Moved', new GLib.Variant('(sii)', [window.title, x, y]))
        } else {
          this.backSoon()
        }
      }),
      on('size-changed', () => {
        this.tellSoon()
        this.backSoon()
      }),
      on('notify::minimized', () => this.tellSoon()),
      on('unmanaged', () => {
        for (const id of this.windows?.get(window) ?? []) window.disconnect(id)
        this.windows?.delete(window)
        this.tellSoon()
      }),
    ])
    settle()
  }

  send(sender, name, value) {
    Gio.DBus.session.emit_signal(sender, PATH, NAME, name, value)
  }

  /** GNOME pulls all windows onto the screen when a panel or the size of a window changes. The mascots may hang over its edge. */
  backSoon() {
    if (this.back) return
    this.back = GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
      this.back = null
      for (const window of this.windows.keys()) {
        const mine = this.find(window)
        if (!mine) continue
        const { x, y } = window.get_frame_rect()
        if (x !== mine.place.x || y !== mine.place.y) this.put(window, mine.place, false)
      }
      return GLib.SOURCE_REMOVE
    })
  }

  /** Once for all that changes at the same time. */
  tellSoon() {
    if (this.soon || !this.apps?.size) return
    this.soon = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 10, () => {
      this.soon = null
      this.tell()
      return GLib.SOURCE_REMOVE
    })
  }

  tell() {
    const workspace = global.workspace_manager.get_active_workspace()
    const isShown = (window) =>
      [Meta.WindowType.NORMAL, Meta.WindowType.DIALOG, Meta.WindowType.MODAL_DIALOG].includes(window.window_type) &&
      !window.minimized && window.located_on_workspace(workspace)
    const all = global.display.sort_windows_by_stacking([...this.windows.keys()]).reverse().filter(isShown)
    const main = global.display.get_primary_monitor()
    const areas = Array.from({ length: global.display.get_n_monitors() }, (_, index) => index)
      .sort((a, b) => Number(b === main) - Number(a === main))
      .map((index) => at(workspace.get_work_area_for_monitor(index)))
    for (const [sender, { pid }] of this.apps) {
      const windows = all.filter((window) => window.get_pid() !== pid).map((window) => (
        { id: window.get_id(), at: at(window.get_frame_rect()), full: window.fullscreen }
      ))
      const own = all.filter((window) => window.get_pid() === pid && !this.find(window))
        .map((window) => ({ title: window.title, at: at(window.get_frame_rect()) }))
      this.send(sender, 'Desk', new GLib.Variant('(s)', [JSON.stringify({ windows, own, areas })]))
    }
  }
}
