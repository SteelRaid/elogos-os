// Elogos OS Notch v23 FINAL - direct port of FluidWin notch (MIT,
// Copyright (c) 2026 Clooudy, clooudfn/FluidWin) notch.h to KDE/QML.
// License text: ../LICENSE-fluidwin-MIT.txt (also in NOTICE).
//
// Ported from notch.h (1719 lines upstream) as close as QML allows:
//  - Shape (ridisegna, CLASSICO): black, attached to the top edge,
//    6px reverse-curve fillets (raccordi) into the top edge, rounded
//    bottom corners radius R. No floating pill, no border/highlight.
//  - Spring (Molla, k=320, z=0.76): width/height/radius chase the
//    target with the same integrator + stop thresholds (0.3 / 3),
//    ~2.5% jelly overshoot. dt clamped 0.001..0.034 (fotogramma).
//  - Scene sizes (misura): ORA w=max(200, lo+7+lg+48) h22 R9, hover
//    swell +14w +5h R11; MUSICA w=largoOra+62 h22 R9; VOLUME
//    292x32 R14; APERTO 372x96 R26 (in the dialog, see below).
//  - Rest content (ora): time 12.5px semibold + day 9.5px at 0.66
//    opacity, 7px gap, thin underline under the day (0.38 opacity).
//    Day format "dddd d MMMM" (dock.h testoNotch).
//  - Volume scene (volumeScena, fixed notch): speaker glyph at
//    L+22, bar L+52..L+w-58 height 7 (bh 3.5), number right-aligned
//    ending L+w-18, shown 1.4s (fineVolume = now + 1.4).
//  - Music rest (MUSICA): 14px cover/note at L+12, time+day centre,
//    4 dancing bars (barrette: 2.4 wide, max 12 high,
//    k=0.35+0.65*|sin(t*(5.1+i*1.7)+i*1.3)|) at right L+w-25.
//  - Open music (aperto): 62px cover at (20,17) r12, title 13.5px
//    semibold at x100 y14, artist 11px 0.62 at y34, bars top-right,
//    prev/play/next glyphs (triangles / pause bars) with 17px
//    hover disc at 0.16 opacity.
//  - Hover dwell (controlla): mouse still over notch 6x50ms=300ms
//    opens (sopra), leaves after 5x50ms=250ms once the pointer is
//    off both notch and dialog. Click pins it open/closed instead.
//    Content crossfade 0.32s. Expanded dialog is NoBackground +
//    non-floating so the black shape sits flush, no themed frame.
// Not ported (Windows-only / no KDE equivalent in a plasmoid):
//  Win32 layered window + Direct2D/DirectWrite drawing, mouse
//  transparency, fullscreen auto-hide, notifications scene, shelf
//  drag-and-drop, timer scenes, mic/cam sensor dots, DND/keep-awake
//  signs, cover-art bitmap (Elogos probe reads MPRIS title only).
// Elogos additions below the FluidWin APERTO block in the dialog:
//  volume slider (mute-aware; speaker icon toggles mute, moving
//  the slider unmutes) + Search/Overview/Notifications/Settings/
//  Dark-Light/Lock buttons (existing Elogos controls, kept).
// Note: org.chessos.* id, chess50-* icon files, chess-settings
// binary and ~/.config/chess-os/ paths keep their on-disk names.
// Carrier: 34px non-floating top panel (strut, windows never slide
// under it); APERTO/dialog grows downward from the notch shape.
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.plasma5support as Plasma5Support

PlasmoidItem {
    id: root
    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    Layout.preferredWidth: 384; Layout.minimumWidth: 384; Layout.maximumWidth: 384
    Layout.preferredHeight: 34; Layout.minimumHeight: 34; Layout.maximumHeight: 34
    implicitWidth: 384; implicitHeight: 34

    property string clock: Qt.formatTime(new Date(), "hh:mm")
    property string dayText: Qt.formatDate(new Date(), "dddd d MMMM")
    property int volume: -1
    property bool muted: false
    property string track: ""
    property bool hovered: false      // mouse over notch (swell)
    property bool dialogHovered: false // mouse over expanded dialog
    property bool sopra: false        // dwell-open (FluidWin sopra)
    // Dialog visibility lives here, not on the Dialog id: ids inside
    // compactRepresentation are not visible from root handlers.
    property bool dialogOpen: false
    property string scene: "ora"      // ora | volume | musica
    property bool transientReady: false
    property double fineVolume: 0

    // --- FluidWin misuraOra: largoOra = max(200, lo + 7 + lg + 48)
    TextMetrics { id: tmOra; font.pixelSize: 13; font.weight: Font.DemiBold; text: root.clock }
    TextMetrics { id: tmGiorno; font.pixelSize: 10; font.weight: Font.Medium; text: root.dayText }
    readonly property real lo: tmOra.advanceWidth
    readonly property real lg: tmGiorno.advanceWidth
    readonly property real largoOra: Math.round(Math.max(200, lo + 7 + lg + 48))

    // --- FluidWin Molla (spring), verbatim algorithm in JS
    property var mw: ({x: 0, v: 0, obj: 0, k: 320, z: 0.76})
    property var mh: ({x: 0, v: 0, obj: 0, k: 320, z: 0.76})
    property var mr: ({x: 0, v: 0, obj: 0, k: 320, z: 0.76})
    function passo(m, dt) {
        var c = 2 * Math.sqrt(m.k) * m.z;
        m.v += (-m.k * (m.x - m.obj) - c * m.v) * dt; m.x += m.v * dt;
        if (Math.abs(m.x - m.obj) < 0.3 && Math.abs(m.v) < 3) { m.x = m.obj; m.v = 0; return false; }
        return true;
    }
    // --- FluidWin misura(scene) -> [w, h, R]
    function misura(s) {
        if (s === "musica") return [largoOra + 62, 22, 9];
        if (s === "volume") return [292, 32, 14];
        var w = largoOra, h = 22, R = 9;               // ORA
        if (hovered) { w += 14; h += 5; R = 11; }      // mouse sopra: si gonfia
        return [Math.round(w), Math.round(h), Math.round(R)];
    }
    function bersagli(subito) {
        var t = misura(scene);
        mw.obj = t[0]; mh.obj = t[1]; mr.obj = t[2];
        if (subito || mw.x === 0) { mw.x = t[0]; mh.x = t[1]; mr.x = t[2]; mw.v = mh.v = mr.v = 0; syncShape(); return; }
        springTimer.start();
    }
    property double tPrec: 0
    property real curW: 200; property real curH: 22; property real curR: 9
    // No shape.requestPaint() here: "shape" is an id inside
    // compactRepresentation (and fullRepresentation reuses that
    // component, so the id is not a reliable root-scope handle).
    // The Canvas repaints itself on width/height/radius change.
    function syncShape() { curW = mw.x; curH = mh.x; curR = mr.x; }
    Timer { id: springTimer; interval: 16; repeat: true; onTriggered: {
        var now = Date.now() / 1000;
        var dt = Math.max(0.001, Math.min(0.034, now - root.tPrec));
        root.tPrec = now;
        var ancora = false;
        ancora = root.passo(root.mw, dt) || ancora;
        ancora = root.passo(root.mh, dt) || ancora;
        ancora = root.passo(root.mr, dt) || ancora;
        root.syncShape();
        if (!ancora) stop();
    } }
    function setScene(s) { if (scene !== s) { scene = s; } bersagli(false); }
    function refreshScene() {
        if (Date.now() / 1000 < fineVolume) setScene("volume");
        else if (track !== "" && track !== "none") setScene("musica");
        else setScene("ora");
    }
    onVolumeChanged: if (volume >= 0 && transientReady && !dialogOpen) {
        fineVolume = Date.now() / 1000 + 1.4; refreshScene(); volumeTimer.restart(); }
    onMutedChanged: if (transientReady && !dialogOpen) {
        fineVolume = Date.now() / 1000 + 1.4; refreshScene(); volumeTimer.restart(); }
    onTrackChanged: if (transientReady) refreshScene()
    onHoveredChanged: bersagli(false)
    onLargoOraChanged: bersagli(false)
    Timer { id: volumeTimer; interval: 1450; onTriggered: root.refreshScene() }
    Timer { interval: 4000; running: true; onTriggered: root.transientReady = true }
    // FluidWin dwell: attesa >= 6 ticks of 50ms opens, fuori >= 5
    // ticks (250ms) closes. Dwell-open is hover-transient; a click
    // pins the dialog open (sopra=false) or closes it, and stops
    // the dwell timer so it cannot reopen until the next entry.
    Timer { id: dwellTimer; interval: 300; onTriggered: {
        if (root.hovered && !root.dialogOpen) {
            root.sopra = true; probe.refresh(); root.dialogOpen = true;
        } } }
    Timer { id: dwellCloseTimer; interval: 250; onTriggered: {
        if (root.sopra && !root.hovered && !root.dialogHovered) {
            root.sopra = false; root.dialogOpen = false;
        } } }
    function scheduleDwellClose() {
        if (sopra && dialogOpen && !hovered && !dialogHovered)
            dwellCloseTimer.restart();
    }
    function notchEntered() {
        hovered = true; dwellCloseTimer.stop();
        if (!dialogOpen) dwellTimer.restart();
    }
    function notchExited() {
        hovered = false; dwellTimer.stop(); scheduleDwellClose();
    }
    function notchClicked() {
        probe.refresh();
        dwellTimer.stop(); dwellCloseTimer.stop();
        sopra = false; dialogOpen = !dialogOpen;
    }
    function toggleMute() {
        muted = !muted;
        exec.run("pactl set-sink-mute @DEFAULT_SINK@ " + (muted ? "1" : "0"));
    }
    Timer { interval: 5000; running: true; repeat: true; onTriggered: {
        root.clock = Qt.formatTime(new Date(), "hh:mm");
        root.dayText = Qt.formatDate(new Date(), "dddd d MMMM");
        probe.refresh(); } }
    Plasma5Support.DataSource { id: exec; engine: "executable"; connectedSources: []
        onNewData: (src, data) => disconnectSource(src)
        function run(cmd) { connectSource(cmd); } }
    Plasma5Support.DataSource { id: probe; engine: "executable"; connectedSources: []
        onNewData: (src, data) => { disconnectSource(src);
            var lines = (data["stdout"] || "").trim().split("\n");
            for (var i = 0; i < lines.length; i++) {
                if (lines[i].indexOf("VOL=") === 0) {
                    var v = parseInt(lines[i].substring(4));
                    if (!isNaN(v)) root.volume = v;
                }
                else if (lines[i].indexOf("MUTE=") === 0)
                    root.muted = lines[i].substring(5) === "yes";
                else if (lines[i].indexOf("TRACK=") === 0) root.track = lines[i].substring(6);
            } }
        function refresh() { connectSource("echo VOL=$(pactl get-sink-volume @DEFAULT_SINK@ 2>/dev/null | grep -o '[0-9]*%' | head -1 | tr -d %); echo MUTE=$(pactl get-sink-mute @DEFAULT_SINK@ 2>/dev/null | grep -o 'yes\\|no' | head -1); svc=$(qdbus6 2>/dev/null | grep -m1 org.mpris.MediaPlayer2); echo TRACK=$( [ -n \"$svc\" ] && qdbus6 \"$svc\" /org/mpris/MediaPlayer2 org.freedesktop.DBus.Properties.Get org.mpris.MediaPlayer2.Player Metadata 2>/dev/null | grep -m1 title || echo none)"); } }
    Component.onCompleted: { bersagli(true); probe.refresh(); }

    component IslandButton: Item {
        property string label: ""
        property string iconName: ""
        signal clicked()
        Layout.fillWidth: true; implicitHeight: 58
        scale: btnMouse.pressed ? 0.94 : 1.0
        Behavior on scale { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
        Rectangle { anchors.fill: parent; radius: 16
            color: btnMouse.pressed ? Qt.rgba(1,1,1,0.18) : Qt.rgba(1,1,1,0.08)
            Behavior on color { ColorAnimation { duration: 110 } } }
        Image { width: 38; height: 38; sourceSize.width: 128; sourceSize.height: 128
            anchors.horizontalCenter: parent.horizontalCenter; anchors.top: parent.top
            anchors.topMargin: -3; fillMode: Image.PreserveAspectFit; smooth: true
            source: "file:///usr/share/icons/hicolor/128x128/apps/" + iconName + ".png" }
        PlasmaComponents.Label { text: label; color: "white"; opacity: 0.85
            font.pixelSize: 11; anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom; anchors.bottomMargin: 7 }
        MouseArea { id: btnMouse; anchors.fill: parent; onClicked: parent.clicked() }
    }
    // FluidWin barrette: 4 bars, 2.4 wide, max 12 high, sine dance
    component Barrette: Canvas {
        width: 13; height: 12
        property double t: 0
        Timer { interval: 90; running: parent.visible; repeat: true
            onTriggered: { parent.t = Date.now() / 1000; parent.requestPaint(); } }
        onPaint: { var ctx = getContext("2d"); ctx.clearRect(0, 0, width, height);
            ctx.fillStyle = "rgba(255,255,255,0.9)";
            var lb = 2.4, passo = (13 - lb) / 3;
            for (var i = 0; i < 4; i++) {
                var k = 0.35 + 0.65 * Math.abs(Math.sin(t * (5.1 + i * 1.7) + i * 1.3));
                var hb = Math.max(2.4, 12 * k);
                ctx.fillRect(i * passo, 6 - hb / 2, lb, hb);
            } }
    }

    compactRepresentation: Item {
        implicitWidth: 384; implicitHeight: 34
        // FluidWin CLASSICO shape: attached top, 6px fillets, R bottom
        Canvas {
            id: shape
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: parent.top
            width: Math.max(2, root.curW) + 12
            height: Math.max(8, root.curH)
            // Spring repaint, in-scope: geometry follows curW/curH,
            // radius-only changes are caught by paintR.
            property real paintR: root.curR
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()
            onPaintRChanged: requestPaint()
            onPaint: {
                var ctx = getContext("2d");
                ctx.clearRect(0, 0, width, height);
                var fr = 6;                                   // raccordo
                var w = Math.max(2, root.curW), h = Math.max(fr + 2, root.curH);
                var R = Math.max(0, Math.min(root.curR, Math.min(w / 2, h - fr)));
                var x0 = (width - w) / 2, x1 = x0 + w;
                ctx.beginPath();
                ctx.moveTo(x0 - fr, 0);
                ctx.arc(x0 - fr, fr, fr, -Math.PI / 2, 0, false);       // raccordo sinistra
                ctx.lineTo(x0, h - R);
                ctx.arc(x0 + R, h - R, R, Math.PI, Math.PI / 2, true);  // angolo basso sinistra
                ctx.lineTo(x1 - R, h);
                ctx.arc(x1 - R, h - R, R, Math.PI / 2, 0, true);        // angolo basso destra
                ctx.lineTo(x1, fr);
                ctx.arc(x1 + fr, fr, fr, Math.PI, -Math.PI / 2, false); // raccordo destra
                ctx.closePath();
                ctx.fillStyle = "#000000";
                ctx.fill();
            }
        }
        // content clipped to the spring shape box
        Item {
            id: contentBox
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: parent.top
            width: Math.max(2, root.curW); height: Math.max(8, root.curH)
            clip: true
            // ORA / MUSICA: time + day (FluidWin ora())
            Item {
                anchors.fill: parent
                opacity: root.scene === "volume" ? 0 : 1
                Behavior on opacity { NumberAnimation { duration: 320 } }
                Row {
                    anchors.centerIn: parent; spacing: 7
                    PlasmaComponents.Label { text: root.clock; color: "white"
                        font.pixelSize: 13; font.weight: Font.DemiBold
                        anchors.verticalCenter: parent.verticalCenter }
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        PlasmaComponents.Label { text: root.dayText; color: "white"
                            opacity: 0.66; font.pixelSize: 10; font.weight: Font.Medium }
                        Rectangle { width: parent.width; height: 1
                            color: Qt.rgba(1, 1, 1, 0.38) }
                    }
                }
                // MUSICA: note left, bars right
                Image { width: 14; height: 14; sourceSize.width: 128; sourceSize.height: 128
                    x: 12; anchors.verticalCenter: parent.verticalCenter
                    visible: root.scene === "musica"
                    fillMode: Image.PreserveAspectFit; smooth: true
                    source: "file:///usr/share/icons/hicolor/128x128/apps/chess50-music.png" }
                Barrette { x: parent.width - 25; anchors.verticalCenter: parent.verticalCenter
                    visible: root.scene === "musica" }
            }
            // VOLUME (FluidWin volumeScena, fixed): speaker, bar, number
            Item {
                anchors.fill: parent
                opacity: root.scene === "volume" ? 1 : 0
                Behavior on opacity { NumberAnimation { duration: 320 } }
                Canvas { id: speaker; width: 22; height: 16
                    x: 11; anchors.verticalCenter: parent.verticalCenter
                    property bool muted: root.muted
                    onMutedChanged: requestPaint()
                    onPaint: { var ctx = getContext("2d"); ctx.clearRect(0, 0, 22, 16);
                        ctx.fillStyle = muted ? "rgba(255,255,255,0.55)" : "#ffffff";
                        ctx.strokeStyle = ctx.fillStyle; ctx.lineWidth = 1.7;
                        ctx.beginPath();   // altoparlante polygon (sx=22, s=1)
                        ctx.moveTo(5, 4.8); ctx.lineTo(9, 4.8); ctx.lineTo(14, 0.5);
                        ctx.lineTo(14, 15.5); ctx.lineTo(9, 11.2); ctx.lineTo(5, 11.2);
                        ctx.closePath(); ctx.fill();
                        if (muted) {        // X instead of sound arcs
                            ctx.beginPath();
                            ctx.moveTo(16, 4.5); ctx.lineTo(21, 11.5);
                            ctx.moveTo(21, 4.5); ctx.lineTo(16, 11.5);
                            ctx.stroke();
                        } else {
                            ctx.beginPath(); ctx.arc(14.6, 8, 4.2, -0.9, 0.9, false); ctx.stroke();
                            ctx.beginPath(); ctx.arc(14.6, 8, 7.4, -0.9, 0.9, false); ctx.stroke();
                        }
                    } }
                Rectangle { x: 52; width: parent.width - (root.muted ? 126 : 110)
                    height: 7; radius: 3.5
                    anchors.verticalCenter: parent.verticalCenter
                    color: Qt.rgba(1, 1, 1, 0.2)
                    Rectangle { height: parent.height; radius: 3.5
                        color: root.muted ? Qt.rgba(1, 1, 1, 0.4) : "white"
                        width: root.muted ? 0
                            : Math.max(7, parent.width * Math.max(0, Math.min(100, root.volume)) / 100) } }
                PlasmaComponents.Label { text: root.muted ? "Muted" : root.volume; color: "white"
                    font.pixelSize: 13; font.weight: Font.DemiBold
                    anchors.right: parent.right; anchors.rightMargin: 18
                    anchors.verticalCenter: parent.verticalCenter }
            }
            MouseArea { id: pillMouse; anchors.fill: parent; preventStealing: true; hoverEnabled: true
                onEntered: root.notchEntered()
                onExited: root.notchExited()
                onClicked: root.notchClicked() }
        }
        // v26: root-level input area over the whole notch shape.
        // The inner MouseArea inside the clipped contentBox missed
        // clicks in QEMU (dialog never opened); this sits on top.
        MouseArea {
            id: notchInput
            z: 99
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: parent.top
            width: Math.max(120, root.curW + 12)
            height: Math.max(26, root.curH)
            hoverEnabled: true
            preventStealing: true
            onEntered: root.notchEntered()
            onExited: root.notchExited()
            onClicked: root.notchClicked()
        }
        PlasmaCore.Dialog {
            id: notchDialog
            location: PlasmaCore.Types.TopEdge
            hideOnWindowDeactivate: true
            // No themed frame/margin and no float gap: the black
            // APERTO shape itself is the background, flush to the
            // top edge like the compact notch.
            backgroundHints: PlasmaCore.Dialog.NoBackground
            // Dialog.floating is int (0 = non-floating), NOT bool:
            // assigning a bool failed applet load in v31 QEMU
            // (main.qml:357 "Invalid property assignment: int
            // expected"), leaving only the fallback icon, no
            // shape/time pill. AppletPopup.floating is the bool one.
            floating: 0
            visualParent: contentBox
            visible: root.dialogOpen
            property real anim: 0
            Behavior on anim { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
            onVisibleChanged: {
                anim = visible ? 1 : 0;
                // hideOnWindowDeactivate hides behind our back:
                // resync so the next open is a real change.
                if (!visible) {
                    root.dialogOpen = false; root.sopra = false;
                    root.dialogHovered = false;
                }
            }
            mainItem: Item {
                implicitWidth: 372; implicitHeight: 356; width: 372; height: 356
                scale: 0.92 + 0.08 * notchDialog.anim
                opacity: notchDialog.anim
                transformOrigin: Item.Top
                // Dwell-close grace: moving notch -> dialog must
                // not close it; leaving both closes after 250ms.
                HoverHandler {
                    onHoveredChanged: {
                        root.dialogHovered = hovered;
                        if (hovered) dwellCloseTimer.stop();
                        else root.scheduleDwellClose();
                    }
                }
                // same FluidWin shape, APERTO width 372, R26 bottom
                Canvas { anchors.fill: parent
                    onPaint: { var ctx = getContext("2d"); ctx.clearRect(0, 0, width, height);
                        var fr = 6, R = 26, x0 = 6, x1 = width - 6, h = height;
                        ctx.beginPath();
                        ctx.moveTo(x0 - fr, 0);
                        ctx.arc(x0 - fr, fr, fr, -Math.PI / 2, 0, false);
                        ctx.lineTo(x0, h - R);
                        ctx.arc(x0 + R, h - R, R, Math.PI, Math.PI / 2, true);
                        ctx.lineTo(x1 - R, h);
                        ctx.arc(x1 - R, h - R, R, Math.PI / 2, 0, true);
                        ctx.lineTo(x1, fr);
                        ctx.arc(x1 + fr, fr, fr, Math.PI, -Math.PI / 2, false);
                        ctx.closePath(); ctx.fillStyle = "#000000"; ctx.fill(); } }
                ColumnLayout { anchors.fill: parent
                    anchors.leftMargin: 20; anchors.rightMargin: 20
                    anchors.topMargin: 14; anchors.bottomMargin: 16; spacing: 10
                    // FluidWin APERTO music block (372x96 metrics)
                    RowLayout { Layout.fillWidth: true; spacing: 18
                        Rectangle { width: 62; height: 62; radius: 12
                            Layout.preferredWidth: 62; Layout.preferredHeight: 62
                            color: Qt.rgba(1, 1, 1, 0.12)
                            Image { width: 44; height: 44; anchors.centerIn: parent
                                sourceSize.width: 128; sourceSize.height: 128
                                fillMode: Image.PreserveAspectFit; smooth: true
                                source: "file:///usr/share/icons/hicolor/128x128/apps/chess50-music.png" } }
                        ColumnLayout { Layout.fillWidth: true; spacing: 2
                            PlasmaComponents.Label {
                                text: root.track !== "" && root.track !== "none" ? root.track : "No music playing"
                                color: "white"; font.pixelSize: 14; font.weight: Font.DemiBold
                                elide: Text.ElideRight; Layout.fillWidth: true }
                            PlasmaComponents.Label { text: root.clock + "  ·  " + root.dayText
                                color: "white"; opacity: 0.62; font.pixelSize: 11
                                elide: Text.ElideRight; Layout.fillWidth: true }
                            RowLayout { spacing: 18; Layout.topMargin: 4
                                PlasmaComponents.Button { text: "Prev"
                                    onClicked: exec.run("svc=$(qdbus6 | grep -m1 org.mpris.MediaPlayer2); [ -n \"$svc\" ] && qdbus6 \"$svc\" /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player.Previous") }
                                PlasmaComponents.Button { text: "Play"
                                    onClicked: exec.run("svc=$(qdbus6 | grep -m1 org.mpris.MediaPlayer2); [ -n \"$svc\" ] && qdbus6 \"$svc\" /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player.PlayPause") }
                                PlasmaComponents.Button { text: "Next"
                                    onClicked: exec.run("svc=$(qdbus6 | grep -m1 org.mpris.MediaPlayer2); [ -n \"$svc\" ] && qdbus6 \"$svc\" /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player.Next") }
                                Barrette { visible: root.track !== "" && root.track !== "none" } } }
                    }
                    RowLayout { Layout.fillWidth: true; spacing: 10
                        Image { width: 30; height: 30; Layout.preferredWidth: 30; Layout.preferredHeight: 30
                            sourceSize.width: 128; sourceSize.height: 128
                            fillMode: Image.PreserveAspectFit; smooth: true
                            opacity: root.muted ? 0.45 : 1.0
                            source: "file:///usr/share/icons/hicolor/128x128/apps/chess50-settings-sound.png"
                            MouseArea { anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.toggleMute() } }
                        QQC2.Slider { Layout.fillWidth: true; from: 0; to: 100
                            value: root.volume >= 0 ? root.volume : 50
                            onMoved: { root.volume = Math.round(value);
                                root.muted = false;   // moving slider unmutes
                                exec.run("pactl set-sink-mute @DEFAULT_SINK@ 0; pactl set-sink-volume @DEFAULT_SINK@ " + Math.round(value) + "%"); } }
                        PlasmaComponents.Label {
                            text: root.muted ? "Muted" : (root.volume >= 0 ? root.volume : 50) + "%"
                            color: "white"; font.pixelSize: 13 } }
                    GridLayout { Layout.fillWidth: true; columns: 3
                        columnSpacing: 10; rowSpacing: 10
                        IslandButton { label: "Search"; iconName: "chess50-search"
                            onClicked: { root.dialogOpen = false; exec.run("krunner >/dev/null 2>&1 &"); } }
                        IslandButton { label: "Overview"; iconName: "chess50-task-manager"
                            onClicked: { root.dialogOpen = false;
                                exec.run("qdbus6 org.kde.kglobalaccel /component/kwin org.kde.kglobalaccel.Component.invokeShortcut Overview"); } }
                        IslandButton { label: "Notifications"; iconName: "chess50-settings-notifications"
                            onClicked: { root.dialogOpen = false;
                                exec.run("qdbus6 org.kde.kglobalaccel /component/plasmashell org.kde.kglobalaccel.Component.invokeShortcut \"Show Notification History\""); } }
                        IslandButton { label: "Settings"; iconName: "chess50-settings"
                            onClicked: { root.dialogOpen = false; exec.run("chess-settings >/dev/null 2>&1 &"); } }
                        IslandButton { label: "Dark / Light"; iconName: "chess50-settings-appearance"
                            onClicked: exec.run("elogos-theme toggle") }
                        IslandButton { label: "Lock"; iconName: "chess50-action-lock"
                            onClicked: { root.dialogOpen = false; exec.run("loginctl lock-session"); } }
                    }
                }
            }
        }
    }
    fullRepresentation: compactRepresentation
}
