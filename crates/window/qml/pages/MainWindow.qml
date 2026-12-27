pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import QtQuick.Templates as T
import Tactotum

// The window with the pages.
Window {
    id: window

    required property Shell shell
    // One of the pages on the left, or `task` and `run`, which lie behind them.
    property string page: "today"
    // What the page is about: a task, a run, or words to begin with.
    property string about: ""
    property string words: ""
    // Whether the whole program ends. Qt closes every window for that, and stays if one of them objects.
    property bool leaving: false

    // Closed, while the service goes on.
    signal hidden
    signal quitWanted

    // Goes to another page, unless there is something on this one that would be lost.
    function go(page: string, about: string, words: string) {
        const task = content.item as EditorPage;
        if (task && !task.mayLeave()) {
            task.closed.connect(() => window.go(page, about, words));
            return;
        }
        if ((content.item as NotebooksPage)?.mayLeave() === false) {
            say("You are still writing in the notebook. Save it or cancel first.", true);
            return;
        }
        turn(page, about, words);
    }

    function turn(page: string, about: string, words: string) {
        content.sourceComponent = null;
        window.about = about;
        window.words = words;
        window.page = page;
        content.sourceComponent = Qt.binding(() => window.shell.settled ? content.pages[window.page] : welcome);
    }

    function say(words: string, trouble: bool) {
        notice.trouble = trouble;
        notice.words = words;
        notice.visible = true;
        fades.restart();
    }

    title: "Tactotum"
    width: Math.min(1160, Screen.width * 0.9)
    height: Math.min(800, Screen.height * 0.9)
    minimumWidth: 760
    minimumHeight: 540
    color: Theme.ground
    visible: true

    onClosing: close => {
        if (leaving)
            return;
        if (shell.knowsAboutClosing())
            return hidden();
        close.accepted = false;
        farewell.open();
    }

    // Time only passes where somebody can see it.
    Timer {
        id: clock

        running: window.visible
        triggeredOnStart: true
        interval: 1000
        onTriggered: {
            interval = window.shell.tick();
            restart();
        }
    }

    Connections {
        target: window.shell

        // What begins now is counted in seconds.
        function onViewChanged() {
            if (window.shell.view.running && clock.interval > 1000)
                clock.interval = 1000;
        }
    }

    Rail {
        id: rail

        // The first steps have the window to themselves.
        visible: window.shell.settled
        width: visible ? Math.min(implicitWidth, window.width * 0.3) : 0
        height: parent.height
        view: window.shell.view
        page: ({
                "task": "tasks",
                "run": "today",
                "shown": "tasks"
            })[window.page] ?? window.page
        onAsked: page => window.go(page, "", "")
        onStopPressed: run => window.shell.stop(run)
        onGoOnPressed: window.shell.goOn()
        onPauseWanted: days => window.shell.pause(days)
    }

    Column {
        id: troubles

        anchors.left: rail.right
        anchors.right: parent.right

        Repeater {
            model: Rows {
                rows: window.shell.view.troubles
            }

            Message {
                required property var row

                width: troubles.width
                radius: 0
                words: row.words
                button: row.button
                trouble: true
                onPressed: window.shell.connectAgain()
            }
        }
    }

    Loader {
        id: content

        readonly property var pages: ({
                "today": today,
                "tasks": tasks,
                "task": task,
                "run": run,
                "shown": task,
                "show": show,
                "phone": phone,
                "notebooks": notebooks,
                "settings": settings
            })

        anchors.left: rail.right
        anchors.right: parent.right
        anchors.top: troubles.bottom
        anchors.bottom: parent.bottom
        focus: true
        sourceComponent: window.shell.settled ? pages[window.page] : welcome
    }

    Component {
        id: today

        TodayPage {
            onRunWanted: run => window.go("run", run, "")
            onTaskWanted: task => window.go("task", task, "")
            onNewTaskWanted: words => window.go("task", "", words)
        }
    }

    Component {
        id: run

        RunPage {
            run: window.about
            onClosed: window.go("today", "", "")
            onTaskWanted: task => window.go("task", task, "")
            onNewTaskWanted: words => window.go("task", "", words)
            onShowingWanted: window.go("show", "", "")
        }
    }

    Component {
        id: tasks

        TasksPage {
            onTaskWanted: task => window.go("task", task, "")
            onNewTaskWanted: words => window.go("task", "", words)
            onShowingWanted: window.go("show", "", "")
        }
    }

    Component {
        id: welcome

        WelcomePage {
            onStopWanted: run => window.shell.stop(run)
            onFinished: {
                window.page = "today";
                window.shell.settleIn(true);
            }
        }
    }

    Component {
        id: show

        ShowPage {
            onDrafted: window.go("shown", "", "")
            onPhoneWanted: window.go("phone", "", "")
        }
    }

    Component {
        id: phone

        PhonePage {}
    }

    Component {
        id: notebooks

        NotebooksPage {
            onRunWanted: run => window.go("run", run, "")
        }
    }

    Component {
        id: settings

        SettingsPage {
            onFirstStepsWanted: window.shell.settleIn(false)
        }
    }

    Component {
        id: task

        EditorPage {
            task: window.about
            words: window.words
            shown: window.page === "shown"
            onClosed: window.turn("tasks", "", "")
            onRunWanted: run => window.go("run", run, "")
        }
    }

    // A slip of paper at the lower edge. What went well goes away by itself.
    Message {
        id: notice

        anchors.horizontalCenter: content.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Theme.gap5
        width: Math.min(content.width - 2 * Theme.gap5, Theme.sized(560))
        visible: false
        words: ""
        closes: true
        border.width: Theme.line
        border.color: trouble ? Theme.trouble : Theme.edge
        onClosed: visible = false

        Timer {
            id: fades

            interval: 6000
            onTriggered: if (!notice.trouble)
                notice.visible = false
        }
    }

    Repeater {
        model: window.shell.view.pages

        Item {
            id: way

            required property int index
            required property var modelData

            Shortcut {
                sequence: "Ctrl+" + (way.index + 1)
                onActivated: window.go(way.modelData.key, "", "")
            }
        }
    }

    Dialog {
        id: farewell

        title: "Tactotum goes on working"
        yes: "Close the window"
        no: "Quit Tactotum"
        closePolicy: T.Popup.NoAutoClose
        onAccepted: {
            window.shell.toldAboutClosing();
            window.hidden();
        }
        onRejected: window.quitWanted()

        contentItem: Words {
            text: "Your tasks are done on time even without this window. The icon next to the clock brings it back, and can also pause or quit Tactotum. You will not be asked again."
        }
    }
}
