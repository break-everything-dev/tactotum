pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// What tasks remember from one time to the next: to read, to correct, and to see how it came about.
Page {
    id: page

    property string part: "page"
    property bool writing: false
    readonly property var view: notebooks.view

    signal runWanted(string run)

    title: "Notebooks"

    // As on the page of a task: whoever has written something is asked before it is lost.
    function mayLeave(): bool {
        return !writing || pen.text === view.text;
    }

    Notebooks {
        id: notebooks
    }

    Nothing {
        width: page.room
        visible: page.view.empty
        title: "No notebooks yet"
        words: "A task that should go on tomorrow where it has stopped today gets a notebook: choose “Its own notebook” when you write it. After each run it notes down how things stand, and you can read and correct that here."
    }

    Segments {
        width: page.room
        visible: page.view.books.length > 1
        label: "Notebook"
        value: page.view.name
        options: page.view.books.map(book => ({
                    key: book.key,
                    words: book.key
                }))
        onAsked: key => {
            page.writing = false;
            notebooks.open(key);
        }
    }

    Rectangle {
        width: page.room
        visible: !page.view.empty && page.view.loaded
        implicitHeight: sheet.height + 2 * Theme.gap5
        radius: Theme.corner
        color: Theme.sheet

        Column {
            id: sheet

            x: page.narrow ? Theme.gap4 : Theme.gap6
            y: Theme.gap5
            width: parent.width - 2 * x
            spacing: Theme.gap4

            Heading {
                width: parent.width
                text: page.view.name
                font: Theme.titled(28)
            }

            Words {
                width: parent.width
                text: page.view.about
                color: Theme.soft
            }

            Segments {
                width: parent.width
                label: "What to see"
                value: page.part
                options: [
                    {
                        key: "page",
                        words: "How things stand"
                    },
                    {
                        key: "versions",
                        words: "Earlier versions"
                    },
                    {
                        key: "journal",
                        words: "What happened"
                    }
                ]
                onAsked: key => page.part = key
            }

            PaperPage {
                width: Math.min(parent.width, Theme.sized(700))
                visible: page.part === "page" && !page.writing
                blocks: page.view.page
            }

            Writing {
                id: pen

                width: parent.width
                visible: page.part === "page" && page.writing
                label: "The page"
            }

            Flow {
                width: parent.width
                visible: page.part === "page"
                spacing: Theme.gap2

                Button {
                    visible: !page.writing
                    symbol: "pencil"
                    text: "Change it"
                    onClicked: {
                        pen.text = page.view.text;
                        page.writing = true;
                        pen.forceActiveFocus();
                    }
                }

                Button {
                    visible: page.writing
                    look: "solid"
                    text: "Save"
                    onClicked: {
                        notebooks.write(pen.text);
                        page.writing = false;
                    }
                }

                Button {
                    visible: page.writing
                    text: "Cancel"
                    onClicked: page.writing = false
                }

                Button {
                    visible: !page.writing
                    look: "quiet"
                    symbol: "trash-2"
                    text: "Delete…"
                    onClicked: removal.open()
                }
            }

            VersionsPart {
                width: parent.width
                visible: page.part === "versions"
                notebooks: notebooks
            }

            JournalPart {
                width: parent.width
                visible: page.part === "journal"
                notebooks: notebooks
                onRunWanted: run => page.runWanted(run)
            }
        }
    }

    Dialog {
        id: removal

        title: "Delete the notebook “" + page.view.name + "”?"
        yes: "Delete it"
        no: "Keep it"
        grave: true
        onAccepted: notebooks.remove()

        contentItem: Words {
            text: "The page, its earlier versions and the journal are gone at once. A task that uses it begins again with an empty one."
        }
    }
}
