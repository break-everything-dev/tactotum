pragma ComponentBehavior: Bound
import QtQml.Models
import QtQuick
import Tactotum

// The program: a connection to the service, an icon next to the clock, and a window that exists only while it
// can be seen. That keeps the program small while it waits.
//
// The window is made by an instantiator and not by a loader. A loader is an item, and Qt shows a window inside an
// item only when that item is shown in a window itself. This one never is.
Item {
    id: main

    // Started with `--hidden`, for instance together with the computer: there is only the icon next to the
    // clock until somebody wants more.
    property bool hidden: Application.arguments.includes("--hidden")

    readonly property alias shell: shell
    readonly property MainWindow window: windows.object as MainWindow

    function openWindow(page: string) {
        windows.active = true;
        if (page !== "")
            window.page = page;
        window.show();
        window.raise();
        window.requestActivate();
    }

    function closeWindow() {
        windows.active = false;
        shell.rest();
    }

    function quit() {
        waiting.start();
        shell.quit();
    }

    function leave() {
        if (window)
            window.leaving = true;
        Qt.quit();
    }

    Shell {
        id: shell

        onComeForward: main.openWindow("")
        onNotice: (words, trouble) => main.window?.say(words, trouble)
        onFinished: main.leave()
    }

    // If the service does not answer any more, it does not keep us either.
    Timer {
        id: waiting

        interval: 1500
        onTriggered: main.leave()
    }

    Instantiator {
        id: windows

        active: !main.hidden
        delegate: MainWindow {
            shell: shell
            // Without an icon there would be no way back, so the window only becomes small.
            onHidden: tray.available || main.hidden ? Qt.callLater(main.closeWindow) : showMinimized()
            onQuitWanted: main.quit()
        }
    }

    Tray {
        id: tray

        shell: shell
        onWindowWanted: main.openWindow("")
        onQuitWanted: main.quit()
    }
}
