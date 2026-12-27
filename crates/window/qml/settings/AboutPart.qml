pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// Which version this is, where things are, and whose work is in it.
Part {
    id: part

    required property Preferences preferences
    readonly property var view: preferences.view

    signal firstStepsWanted

    title: "About Tactotum"

    Words {
        width: parent.width
        text: "Version " + part.view.version + (part.view.service !== "" && part.view.service !== part.view.version ? ", with a service of version " + part.view.service : "") + ". Free software under the MIT licence."
    }

    Words {
        width: parent.width
        text: "Nothing is reported to anybody. The only connections are those to your phone and to the models that you have chosen."
    }

    Column {
        id: findings

        width: parent.width
        visible: part.view.findings.length > 0
        spacing: Theme.gap2
        Accessible.role: Accessible.List
        Accessible.name: "What has been found"

        Repeater {
            model: Rows {
                rows: part.view.findings
            }

            Row {
                id: finding

                required property var row

                width: findings.width
                spacing: Theme.gap3

                Touch {
                    id: sign

                    size: Theme.sized(24)
                    how: finding.row.touched
                }

                Column {
                    width: parent.width - sign.width - parent.spacing

                    Words {
                        width: parent.width
                        text: finding.row.what
                    }

                    Words {
                        width: parent.width
                        visible: text !== ""
                        text: finding.row.advice
                        color: Theme.soft
                    }
                }
            }
        }
    }

    Button {
        text: part.view.examining ? "Looking…" : "Look whether everything is there"
        tip: "The phone, the keyring, the model and whatever else is needed"
        enabled: !part.view.examining
        onClicked: part.preferences.examine()
    }

    Words {
        width: parent.width
        text: "Every task is a file that you can read and change: " + part.view.folder
        color: Theme.soft
    }

    Words {
        width: parent.width
        visible: part.view.decoder !== ""
        text: "Moving pictures are shown one by one, because this computer has no decoder for them. " + part.view.decoder
        color: Theme.soft
    }

    Fold {
        width: parent.width
        title: "What it is made of"
        note: "Qt, Proza Libre, Lucide and others, with their licences"

        Words {
            width: parent.width
            text: "Qt, by The Qt Company and contributors: LGPL 3. It is linked dynamically, so you can replace it.\nProza Libre, by Jasper de Waard: SIL Open Font License 1.1.\nLucide, by its contributors: ISC.\nCXX-Qt, by KDAB: MIT or Apache 2.0.\nscrcpy, by Genymobile and Romain Vimont: Apache 2.0.\nOpenH264, by Cisco, if it is installed: BSD.\n\nThe texts of the licences lie with the program. The names of apps, phones and services belong to their owners, who have nothing to do with Tactotum."
            color: Theme.soft
        }
    }

    Column {
        width: parent.width
        spacing: Theme.gap2

        Words {
            width: parent.width
            text: "To remove Tactotum, the program and all that it has stored, enter this in a terminal. It lists everything first, and asks."
            color: Theme.soft
        }

        Command {
            width: Math.min(parent.width, implicitWidth)
            words: "tactotum uninstall"
        }
    }

    Button {
        text: "Take the first steps again"
        onClicked: part.firstStepsWanted()
    }
}
