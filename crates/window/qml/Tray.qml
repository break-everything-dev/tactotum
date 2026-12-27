import QtQuick
import Qt.labs.platform as Desktop
import Tactotum

// The icon next to the clock. As long as the program runs, this is the way back.
Desktop.SystemTrayIcon {
    id: tray

    required property Shell shell

    signal windowWanted
    signal quitWanted

    visible: true
    tooltip: shell.view.tip
    icon.source: "qrc:/tactotum/assets/tactotum-32.png"
    onActivated: reason => {
        if (reason !== Desktop.SystemTrayIcon.Context)
            tray.windowWanted();
    }

    menu: Desktop.Menu {
        Desktop.MenuItem {
            text: tray.shell.view.tip
            enabled: false
        }
        Desktop.MenuSeparator {}
        Desktop.MenuItem {
            text: "Open Tactotum"
            onTriggered: tray.windowWanted()
        }
        Desktop.MenuItem {
            text: tray.shell.view.running ? "Stop “" + tray.shell.view.stops[0].title + "”" : "Stop"
            visible: tray.shell.view.running
            onTriggered: tray.shell.stop(tray.shell.view.stops[0].key)
        }
        Desktop.MenuItem {
            text: tray.shell.view.pause
            enabled: tray.shell.view.connected
            onTriggered: tray.shell.view.paused ? tray.shell.goOn() : tray.shell.pause(0)
        }
        Desktop.MenuSeparator {}
        Desktop.MenuItem {
            text: "Quit Tactotum"
            onTriggered: tray.quitWanted()
        }
    }
}
