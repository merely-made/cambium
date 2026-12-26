#!/usr/bin/env python3
"""The component catalog, operated through AT-SPI from a process of its own.

    linux-catalog-receipt.py <catalog> [<folder for the results>]

The run has a session of its own, with its own bus, its settings in memory and a virtual monitor, so
it neither reads nor changes the settings of the person whose computer it is. It needs mutter,
at-spi2-core and PyGObject."""

import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, Gio, GLib

SESSION, PORTAL = "CAMBIUM_RECEIPT_SESSION", "CAMBIUM_RECEIPT_PORTAL"
SETTINGS = """<node><interface name="org.freedesktop.portal.Settings">
  <method name="ReadAll"><arg type="as" direction="in"/><arg type="a{sa{sv}}" direction="out"/></method>
  <signal name="SettingChanged"><arg type="s"/><arg type="s"/><arg type="v"/></signal>
</interface></node>"""
APPEARANCE, INTERFACE = "org.freedesktop.appearance", "org.gnome.desktop.interface"


def open_session():
    with tempfile.TemporaryDirectory(prefix="cambium-receipt-") as home:
        ours = {name: value for name, value in os.environ.items() if name not in ("DISPLAY", "AT_SPI_BUS_ADDRESS")}
        ours |= {f"XDG_{name}": home for name in ("RUNTIME_DIR", "CONFIG_HOME", "CACHE_HOME", "DATA_HOME")}
        ours |= {SESSION: "1", "GSETTINGS_BACKEND": "memory", "WAYLAND_DISPLAY": "cambium-receipt"}
        ours["GVFS_DISABLE_FUSE"] = "1"  # Its mount would outlive the folder.
        inside = ["dbus-run-session", "--", sys.executable, *sys.argv]
        return subprocess.run(inside, env=ours, check=False).returncode


def stand_in_for_the_portal():
    """Answers for the desktop's settings. Each line of the input is a namespace, a name and a value."""
    said = {}
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    path, interface = "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings"

    def asked(_bus, _sender, _path, _interface, _method, _arguments, answer):
        answer.return_value(GLib.Variant("(a{sa{sv}})", (said,)))

    bus.register_object(path, Gio.DBusNodeInfo.new_for_xml(SETTINGS).interfaces[0], asked)
    Gio.bus_own_name_on_connection(bus, "org.freedesktop.portal.Desktop", Gio.BusNameOwnerFlags.NONE)

    def heard(source, _condition):
        line = source.readline()
        if not line:
            loop.quit()
            return False
        of, name, value = line.split(maxsplit=2)
        value = GLib.Variant.parse(None, value.strip())
        said.setdefault(of, {})[name] = value
        bus.emit_signal(None, path, interface, "SettingChanged", GLib.Variant("(ssv)", (of, name, value)))
        return True

    loop = GLib.MainLoop()
    GLib.io_add_watch(sys.stdin, GLib.PRIORITY_DEFAULT, GLib.IO_IN | GLib.IO_HUP, heard)
    print("ready", flush=True)
    loop.run()


results = []


def until(holds, seconds=30):
    """Whether it comes to hold. On a busy computer a debug build takes seconds to follow."""
    end = time.monotonic() + seconds
    while True:
        began = time.monotonic()
        try:
            if holds():
                return True
        except GLib.Error:  # What it asked was just taken away.
            pass
        if began > end:
            return False
        time.sleep(0.05)


def check(name, holds):
    passed = until(holds)
    results.append({"name": name, "passed": passed})
    print("ok  " if passed else "FAIL", name, flush=True)


class Window:
    def __init__(self, process):
        self.process = process

    def everything(self):
        desktop = Atspi.get_desktop(0)
        apps = [desktop.get_child_at_index(at) for at in range(desktop.get_child_count())]
        left = [app for app in apps if app and app.get_process_id() == self.process]
        while left:
            part = left.pop()
            part.clear_cache_single()
            yield part
            left += filter(None, (part.get_child_at_index(at) for at in range(part.get_child_count())))

    def find(self, role, name):
        named = (part for part in self.everything() if part.get_name() == name)
        return next((part for part in named if part.get_role() == role), None)

    def click(self, role, name):
        self.find(role, name).get_action_iface().do_action(0)

    def write(self, name, text):
        self.find(Atspi.Role.ENTRY, name).get_editable_text_iface().set_text_contents(text)

    def text(self, name):
        text = self.find(Atspi.Role.ENTRY, name).get_text_iface()
        return Atspi.Text.get_text(text, 0, Atspi.Text.get_character_count(text))

    def value(self, name):
        return self.find(Atspi.Role.SLIDER, name).get_value_iface()

    def shows(self, name):
        return any(part.get_name() == name for part in self.everything())

    def has(self, role, name, state):
        found = self.find(role, name)
        return found is not None and found.get_state_set().contains(state)


def ask(bus, of, path, interface, method, *arguments):
    answer = bus.call_sync(of, path, interface, method, *arguments, None, Gio.DBusCallFlags.NONE, -1, None)
    return answer.unpack()


def wait_for(bus, name):
    dbus = "org.freedesktop.DBus"
    if not until(lambda: ask(bus, dbus, "/", dbus, "NameHasOwner", GLib.Variant("(s)", (name,)))[0]):
        raise SystemExit(f"{name} did not start")


def plug_in_a_keyboard(bus):
    """No window has the focus where there is no keyboard. It is there from its first key on, Shift,
    for as long as the bus is open."""
    mutter = "org.gnome.Mutter.RemoteDesktop"
    wait_for(bus, mutter)
    (session,) = ask(bus, mutter, "/org/gnome/Mutter/RemoteDesktop", mutter, "CreateSession", None)
    keyboard = (mutter, session, f"{mutter}.Session")
    ask(bus, *keyboard, "Start", None)
    for is_down in (True, False):
        ask(bus, *keyboard, "NotifyKeyboardKeycode", GLib.Variant("(ub)", (42, is_down)))


def open_accessibility(session, started):
    """Starts what AT-SPI consists of. Fedora doesn't let the bus of such a session do it."""
    launcher, registry = (
        re.search(r"^Exec=(\S+)", pathlib.Path("/usr/share/dbus-1", name).read_text(encoding="utf-8"), re.M)[1]
        for name in ("services/org.a11y.Bus.service", "accessibility-services/org.a11y.atspi.Registry.service")
    )

    started.append(subprocess.Popen([launcher, "--launch-immediately"]))
    a11y = ("org.a11y.Bus", "/org/a11y/bus")
    wait_for(session, a11y[0])
    (address,) = ask(session, *a11y, "org.a11y.Bus", "GetAddress", None)
    kind = Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
    bus = Gio.DBusConnection.new_for_address_sync(address, kind, None, None)
    started.append(subprocess.Popen([registry]))
    wait_for(bus, "org.a11y.atspi.Registry")
    listens = GLib.Variant("(ssv)", ("org.a11y.Status", "IsEnabled", GLib.Variant("b", True)))
    ask(session, *a11y, "org.freedesktop.DBus.Properties", "Set", listens)
    Atspi.init()


def operate(window, prefer):
    role, state = Atspi.Role, Atspi.StateType
    check("a closed disclosure keeps its content", lambda: not window.shows("Controlled detail content"))
    window.click(role.BUTTON, "Node details")
    check("a click opens it", lambda: window.shows("Controlled detail content"))
    window.click(role.BUTTON, "Node details")
    check("and another closes it", lambda: not window.shows("Controlled detail content"))

    window.click(role.COMBO_BOX, "Rendering mode")
    check("a select box opens its list", lambda: window.find(role.LIST_ITEM, "Detailed"))
    check("the option that is chosen says so", lambda: window.has(role.LIST_ITEM, "Balanced", state.SELECTED))
    window.click(role.LIST_ITEM, "Detailed")
    check("a click picks another and closes the list", lambda: not window.find(role.LIST_ITEM, "Detailed"))
    window.click(role.COMBO_BOX, "Rendering mode")
    check("which is chosen from then on", lambda: window.has(role.LIST_ITEM, "Detailed", state.SELECTED))
    window.click(role.LIST_ITEM, "Balanced")

    window.write("Single line", "graphshell")
    check("text reaches a field", lambda: window.text("Single line") == "graphshell")

    before = window.value("Zoom").get_current_value()
    window.value("Zoom").set_current_value(before + 0.05)
    check("a slider goes on by a step", lambda: abs(window.value("Zoom").get_current_value() - before - 0.05) < 0.001)

    window.click(role.BUTTON, "Rename the note")
    check("a dialog opens", lambda: window.has(role.DIALOG, "A new name", state.MODAL))
    check("with the focus in its field", lambda: window.has(role.ENTRY, "Name of the note", state.FOCUSED))
    check("what is behind it is not there", lambda: not window.find(role.SLIDER, "Zoom"))
    window.write("Name of the note", "Lichen")
    window.click(role.BUTTON, "Rename")
    check("its button closes it", lambda: not window.find(role.DIALOG, "A new name"))
    check("and the focus goes back", lambda: window.has(role.BUTTON, "Rename the note", state.FOCUSED))

    window.click(role.CHECK_BOX, "Wrap lines")
    check("a click checks a box", lambda: window.has(role.CHECK_BOX, "Wrap lines", state.CHECKED))
    window.click(role.PAGE_TAB, "Links")
    check("and shows another tab", lambda: window.has(role.PAGE_TAB, "Links", state.SELECTED))

    heard = lambda words: lambda: window.find(role.RADIO_BUTTON, f"As in the system ({words})")
    prefer(APPEARANCE, "color-scheme", "uint32 1")
    check("a dark desktop reaches the catalog", heard("dark"))
    prefer(APPEARANCE, "contrast", "uint32 1")
    check("so does more contrast", heard("more"))
    prefer(INTERFACE, "enable-animations", "false")
    check("so does less motion", heard("reduced"))
    prefer(INTERFACE, "text-scaling-factor", "1.5")
    check("and so does larger text", heard("150%"))


def run(app, out):
    monitor = ["mutter", "--headless", "--wayland", "--no-x11", "--virtual-monitor", "1280x900"]
    started = [subprocess.Popen([*monitor, "--wayland-display", os.environ["WAYLAND_DISPLAY"]])]
    try:
        asks = {**os.environ, PORTAL: "1"}
        talk = {"stdin": subprocess.PIPE, "stdout": subprocess.PIPE, "text": True}
        portal = subprocess.Popen([sys.executable, sys.argv[0]], env=asks, **talk)
        started.append(portal)
        portal.stdout.readline()
        socket = pathlib.Path(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"])
        if not until(socket.exists):
            raise SystemExit("the virtual monitor did not start")
        session = Gio.bus_get_sync(Gio.BusType.SESSION)
        plug_in_a_keyboard(session)
        open_accessibility(session, started)
        started.append(subprocess.Popen([app]))
        window = Window(started[-1].pid)
        if not until(lambda: window.shows("Node details"), 60):
            raise SystemExit("the catalog did not reach AT-SPI")

        def prefer(of, name, value):
            print(of, name, value, file=portal.stdin, flush=True)

        operate(window, prefer)
    finally:
        for process in reversed(started):
            process.kill()
            process.wait()
    failed = [result for result in results if not result["passed"]]
    print(f"{len(results) - len(failed)} of {len(results)} passed")
    if out:
        pathlib.Path(out).mkdir(parents=True, exist_ok=True)
        pathlib.Path(out, "linux-catalog.json").write_text(json.dumps(results, indent=2), encoding="utf-8")
    return 1 if failed else 0


if __name__ == "__main__":
    if PORTAL in os.environ:
        stand_in_for_the_portal()
    elif SESSION in os.environ:
        sys.exit(run(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None))
    else:
        sys.exit(open_session())
