#!/usr/bin/python3
"""Stands in for the part of a desktop that shows notices, writes them down, and presses their buttons when told to.

notices.py FILE        one line of JSON for each notice

    busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications dev.tactotum.Check Press us 7 Later
"""

import json
import sys
import time

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

NAME = "org.freedesktop.Notifications"
PATH = "/org/freedesktop/Notifications"


class Notices(dbus.service.Object):
    def __init__(self, bus, file):
        super().__init__(dbus.service.BusName(NAME, bus, do_not_queue=True), PATH)
        self.file, self.last, self.buttons = file, 0, {}

    def note(self, **what):
        self.file.write(json.dumps({"at": time.time(), **what}, ensure_ascii=False) + "\n")
        self.file.flush()

    @dbus.service.method(NAME, out_signature="as")
    def GetCapabilities(self):
        return ["actions", "body", "body-markup", "persistence"]

    @dbus.service.method(NAME, out_signature="ssss")
    def GetServerInformation(self):
        return ("check-whole", "Tactotum", "1", "1.2")

    @dbus.service.method(NAME, in_signature="susssasa{sv}i", out_signature="u")
    def Notify(self, app, replaces, icon, title, text, actions, hints, expires):
        self.last += 1
        buttons = {str(actions[i + 1]): str(actions[i]) for i in range(0, len(actions) - 1, 2)}
        self.buttons[self.last] = buttons
        self.note(id=self.last, app=str(app), title=str(title), text=str(text), buttons=list(buttons))
        return dbus.UInt32(self.last)

    @dbus.service.method(NAME, in_signature="u")
    def CloseNotification(self, number):
        self.note(closed=int(number))
        self.NotificationClosed(number, dbus.UInt32(3))

    @dbus.service.signal(NAME, signature="uu")
    def NotificationClosed(self, number, why):
        pass

    @dbus.service.signal(NAME, signature="us")
    def ActionInvoked(self, number, key):
        pass

    @dbus.service.method("dev.tactotum.Check", in_signature="us")
    def Press(self, number, label):
        key = self.buttons[int(number)][str(label)]
        self.note(pressed=str(label), on=int(number))
        self.ActionInvoked(number, key)
        self.NotificationClosed(number, dbus.UInt32(2))


DBusGMainLoop(set_as_default=True)
with open(sys.argv[1], "a", encoding="utf-8") as place:
    notices = Notices(dbus.SessionBus(), place)
    GLib.MainLoop().run()
