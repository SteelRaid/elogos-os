// Elogos OS opening animation (KSplash login splash).
// Strict sequence, one centre subject at a time (no overlap):
//   A 0.00-0.85s  hero piece (Elogos logo in liquid-glass ring) springs in
//   B 0.85-1.15s  hero shrinks/fades fully out
//   C 1.20-1.90s  chess board appears in the centre
//     1.55-2.90s  pieces drop in and settle on their squares
//   D 3.10-3.70s  board fades/scales out
//   E 3.75s+      "Elogos OS" title, then notch drops, dock slides up:
//                 the system opens. Nothing shares the centre slot.
// QtQuick only, light on HD400. ksplashqml drives stage 1..5; if the
// desktop is ready sooner KSplash ends the splash, which is fine.
import QtQuick

Rectangle {
    id: root
    color: "#05070d"
    property int stage

    Image {
        anchors.fill: parent
        source: "file:///usr/share/wallpapers/ChessOS/wallpaper.png"
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        opacity: 0
        NumberAnimation on opacity { to: 0.65; duration: 900; easing.type: Easing.OutCubic }
    }

    // ---- Phase A+B: hero piece, alone in the centre, then out ----
    Item {
        id: hero
        anchors.centerIn: parent
        width: 190; height: 190
        opacity: 0; scale: 0.6
        // Standalone animations do not auto-run in QtQuick (only
        // "Animation on <property>" does): running:true or the item
        // stays at opacity 0 forever.
        SequentialAnimation {
            running: true
            ParallelAnimation {           // A: spring in
                NumberAnimation { target: hero; property: "opacity"; to: 1; duration: 450 }
                NumberAnimation { target: hero; property: "scale"; to: 1; duration: 800; easing.type: Easing.OutBack; easing.overshoot: 1.8 }
            }
            PauseAnimation { duration: 50 }   // hold, fully visible ~0.85s
            ParallelAnimation {           // B: out before the board exists
                NumberAnimation { target: hero; property: "opacity"; to: 0; duration: 300 }
                NumberAnimation { target: hero; property: "scale"; to: 0.55; duration: 300; easing.type: Easing.InCubic }
            }
        }
        Rectangle { // liquid glass ring
            anchors.fill: parent; radius: 48
            gradient: Gradient {
                GradientStop { position: 0; color: Qt.rgba(1,1,1,0.30) }
                GradientStop { position: 0.5; color: Qt.rgba(0.8,0.9,1,0.12) }
                GradientStop { position: 1; color: Qt.rgba(1,1,1,0.22) }
            }
            border.color: Qt.rgba(1,1,1,0.60); border.width: 1
        }
        Image {
            anchors.centerIn: parent; width: 140; height: 140
            source: "file:///usr/share/icons/hicolor/256x256/apps/elogos-os.png"
            asynchronous: true
            // Overlay icon sync guard: fall back to the shipped chess-os
            // icon rather than showing an empty ring.
            onStatusChanged: if (status === Image.Error)
                source = "file:///usr/share/icons/hicolor/256x256/apps/chess-os.png"
        }
    }

    // ---- Phase C+D: board centre, pieces settle, then out ----
    Item {
        id: boardWrap
        anchors.centerIn: parent
        width: 320; height: 320
        opacity: 0; scale: 0.7
        SequentialAnimation {
            running: true
            PauseAnimation { duration: 1200 }  // hero is gone by 1.15s
            ParallelAnimation {                // C: board appears
                NumberAnimation { target: boardWrap; property: "opacity"; to: 1; duration: 500 }
                NumberAnimation { target: boardWrap; property: "scale"; to: 1; duration: 700; easing.type: Easing.OutBack; easing.overshoot: 1.4 }
            }
            PauseAnimation { duration: 1200 }  // pieces settle (see below)
            ParallelAnimation {                // D: board out
                NumberAnimation { target: boardWrap; property: "opacity"; to: 0; duration: 600 }
                NumberAnimation { target: boardWrap; property: "scale"; to: 0.55; duration: 600; easing.type: Easing.InCubic }
            }
        }
        Grid {
            anchors.fill: parent; columns: 8; rows: 8
            Repeater {
                model: 64
                Rectangle {
                    required property int index
                    width: 40; height: 40
                    color: ((index % 8) + Math.floor(index / 8)) % 2 ? "#2a3d63" : "#dbe7fb"
                    opacity: 0.92
                }
            }
        }
        Repeater { // black pieces drop onto ranks 8-7
            model: ["♜","♞","♝","♛","♚","♝","♞","♜",
                    "♟","♟","♟","♟","♟","♟","♟","♟"]
            Text {
                required property string modelData
                required property int index
                text: modelData; font.pixelSize: 30; color: "#0b1226"
                x: (index % 8) * 40 + 6; y: -160
                SequentialAnimation on y {
                    PauseAnimation { duration: 1550 + index * 45 }
                    NumberAnimation { to: Math.floor(index / 8) * 40 + 4; duration: 600; easing.type: Easing.OutBack; easing.overshoot: 1.6 }
                }
            }
        }
        Repeater { // white pieces rise onto ranks 2-1
            model: ["♙","♙","♙","♙","♙","♙","♙","♙",
                    "♖","♘","♗","♕","♔","♗","♘","♖"]
            Text {
                required property string modelData
                required property int index
                text: modelData; font.pixelSize: 30; color: "#ffffff"
                x: (index % 8) * 40 + 6; y: 460
                SequentialAnimation on y {
                    PauseAnimation { duration: 1550 + index * 45 }
                    NumberAnimation { to: (6 + Math.floor(index / 8)) * 40 + 4; duration: 600; easing.type: Easing.OutBack; easing.overshoot: 1.6 }
                }
            }
        }
    }

    // ---- Phase E: title (centre slot free again), notch, dock ----
    Column {
        anchors.centerIn: parent; spacing: 14
        Text {
            id: titleText
            anchors.horizontalCenter: parent.horizontalCenter
            text: "Elogos OS"; color: "#f0f6ff"; font.pixelSize: 40; font.bold: true
            opacity: 0
            SequentialAnimation {
                running: true
                PauseAnimation { duration: 3750 }  // board gone by 3.70s
                NumberAnimation { target: titleText; property: "opacity"; to: 1; duration: 600 }
            }
        }
        Text {
            id: tagText
            anchors.horizontalCenter: parent.horizontalCenter
            text: "Light. Fast. Yours."; color: "#c7d5ea"; font.pixelSize: 15
            opacity: 0
            SequentialAnimation {
                running: true
                PauseAnimation { duration: 3950 }
                NumberAnimation { target: tagText; property: "opacity"; to: 1; duration: 500 }
                SequentialAnimation {
                    loops: Animation.Infinite
                    NumberAnimation { target: tagText; property: "opacity"; to: 0.35; duration: 700 }
                    NumberAnimation { target: tagText; property: "opacity"; to: 1.0; duration: 700 }
                }
            }
        }
    }

    // notch drops from top, after the board phase
    Rectangle {
        id: notch
        anchors.horizontalCenter: parent.horizontalCenter
        y: -70; width: 300; height: 48; radius: 18; color: "black"
        Row {
            anchors.centerIn: parent; anchors.verticalCenterOffset: 8; spacing: 10
            Text { text: Qt.formatTime(new Date(), "HH:mm"); color: "white"
                   font.pixelSize: 15; font.bold: true }
            Text { text: Qt.formatDate(new Date(), "dddd d MMMM")
                   color: Qt.rgba(1,1,1,0.75); font.pixelSize: 13 }
        }
        SequentialAnimation on y {
            PauseAnimation { duration: 3900 }
            NumberAnimation { to: -18; duration: 650; easing.type: Easing.OutBack; easing.overshoot: 1.4 }
        }
    }

    // dock slides up last: the system opens
    Rectangle {
        id: splashDock
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom; anchors.bottomMargin: -110
        width: 612; height: 72; radius: 24
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.rgba(1,1,1,0.30) }
            GradientStop { position: 0.35; color: Qt.rgba(0.85,0.92,1,0.16) }
            GradientStop { position: 1; color: Qt.rgba(1,1,1,0.26) }
        }
        border.color: Qt.rgba(1,1,1,0.55); border.width: 1
        Rectangle { anchors.top: parent.top; anchors.topMargin: 1
            anchors.horizontalCenter: parent.horizontalCenter
            width: parent.width - 42; height: 1; radius: 1
            color: Qt.rgba(1,1,1,0.85) }
        Row {
            anchors.centerIn: parent; spacing: 8
            Repeater {
                model: ["elogos-os","chess50-files","chess50-browser",
                        "chess50-terminal","chess50-text-editor","chess50-calculator",
                        "chess50-notes","chess50-settings","chess50-software-updater",
                        "chess50-trash"]
                Image {
                    required property string modelData
                    required property int index
                    width: 52; height: 52; sourceSize.width: 128; sourceSize.height: 128
                    source: "file:///usr/share/icons/hicolor/128x128/apps/" + modelData + ".png"
                    SequentialAnimation on scale {
                        PauseAnimation { duration: 4800 + index * 70 }
                        NumberAnimation { to: 1.35; duration: 160; easing.type: Easing.OutCubic }
                        NumberAnimation { to: 1.0; duration: 220; easing.type: Easing.OutCubic }
                    }
                }
            }
        }
        SequentialAnimation on anchors.bottomMargin {
            PauseAnimation { duration: 4100 }
            NumberAnimation { to: 12; duration: 700; easing.type: Easing.OutBack; easing.overshoot: 1.2 }
        }
    }
}
