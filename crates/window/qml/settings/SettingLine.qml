import QtQuick
import Tactotum

// A switch or a number, as model/settings.rs describes it.
Setting {
    id: line

    required property var row
    required property Preferences preferences

    title: row.title
    note: row.note

    Switch {
        visible: line.row.kind === "switch"
        width: visible ? implicitWidth : 0
        height: visible ? implicitHeight : 0
        label: line.row.title
        note: line.row.note
        on: line.row.on
        onAsked: on => line.preferences.switchTo(line.row.key, on)
    }

    Stepper {
        visible: line.row.kind === "number"
        width: visible ? implicitWidth : 0
        height: visible ? implicitHeight : 0
        label: line.row.title
        words: line.row.words
        number: line.row.number
        from: line.row.from
        to: line.row.to
        by: line.row.by
        onAsked: number => line.preferences.setNumber(line.row.key, number)
    }
}
