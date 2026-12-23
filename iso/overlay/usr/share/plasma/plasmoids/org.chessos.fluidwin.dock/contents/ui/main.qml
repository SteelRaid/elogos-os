// Elogos OS Dock v25 - LIQUID GLASS dock, pill GROWS with magnification
// (v24 pill was fixed-height: magnified icons overflowed top/bottom).
// v24 LIQUID GLASS dock (Heitik: replace dock with
// liquid glass). Clear translucent body so KWin blur (BlurStrength=9)
// frosts the wallpaper through it, bright specular top band, white
// refraction rim, bottom caustic line, mouse-following sheen.
// liquid-rust is wgpu/Rust (cannot run inside Plasma QML on HD400);
// FluidWin glass is Win32/Direct2D - so glass optics are recreated
// in QML, no verbatim upstream code claimed. Magnification wave,
// launch bounce and KWin magiclamp genie minimize unchanged.
// v23 motion: slide-up entrance, pill width animates with the
// magnification wave, label rises with it, running dot fades in,
// bounce higher/softer. Icon size now honours the iconSize config
// (Settings > Dock & Notch writes 48/52/56, applies re-login).
// (FluidWin is Windows C++/Direct2D, cannot run on KDE; MIT concept only).
// Geometry (stage-verified, screenshots-v22-stage/):
//   icon visual 52, pitch 58 (6 gap), pill h68 r21, side pad 9,
//   separator 1x40, trash after separator, running dot 4px,
//   bottom gap 8. His 150 icons carry ~17% transparent padding per
//   side (glyph = 66% of file), so the Image box is 79px for a 52px
//   visible glyph - v21 drew the box at 54, glyph only ~36, hence
//   tiny icons in a fat empty pill.
// Motion: continuous gaussian magnification following mouse X
//   scale = 1 + 0.55*exp(-(d/72)^2)  (1.55 / 1.29 / 1.04 at 0/58/116px)
// bottom-anchored, cells widen so neighbours push apart and the pill
// grows; label fades+rises 140ms; launch bounce -28px until window
// appears (12s cap); press scale 0.92. No hover highlight tile
// (macOS has none - v21 tile read as slop).
// v31 dock fixes: ONE smoothing stage (smoothMouseX only, no
// Behaviors on derived width/scale/pill size), whole-pill hover
// catcher (side padding/separator/grown top strip keep the wave
// alive), visible running dot (6px + dark rim), glassOpacity
// wired into the glass gradient, intellihide (slides away when a
// window is maximized/fullscreen, 6px peek strip reveals on
// hover; config key intellihide, default on).
import QtQuick
import QtQuick.Layouts
import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.plasma5support as Plasma5Support
import org.kde.taskmanager as TaskManager

PlasmoidItem {
    id: root
    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    toolTipMainText: ""; toolTipSubText: ""
    readonly property int iconVisual: Math.max(44, Math.min(60,
        Plasmoid.configuration.iconSize > 0 ? Plasmoid.configuration.iconSize : 52))
    readonly property int pitch: iconVisual + 6
    readonly property int pillHeight: iconVisual + 16
    readonly property int labelSpace: 78
    property real mouseX: -9999
    property int hoverIndex: -1
    property bool pillHovered: false
    property bool cellHovered: false
    // Single smoothing stage: ONLY smoothMouseX is animated; cell
    // widths, icon scale, pill size, sheen and label rise follow
    // it directly. Stacked 130/140ms Behaviors on each derived
    // property made the magnification wave lag/rubber-band.
    property real smoothMouseX: -9999
    property bool smoothEnabled: true
    Behavior on smoothMouseX {
        enabled: root.smoothEnabled
        NumberAnimation { duration: 90; easing.type: Easing.OutCubic }
    }
    function setMouse(x) {
        // Snap on entry (no sweep in from -9999), smooth inside.
        if (mouseX < -9000) {
            smoothEnabled = false; smoothMouseX = x; smoothEnabled = true;
        } else {
            smoothMouseX = x;
        }
        mouseX = x;
    }
    function clearMouse() {
        smoothEnabled = false; smoothMouseX = -9999; smoothEnabled = true;
        mouseX = -9999; hoverIndex = -1;
    }
    // glassOpacity config (30-100, default 72) scales the glass
    // gradient alphas; 72 keeps the tuned v25 look unchanged.
    readonly property real glassFactor: Math.max(0.3, Math.min(1.4,
        (Plasmoid.configuration.glassOpacity > 0
            ? Plasmoid.configuration.glassOpacity : 72) / 72))
    // Intellihide config: hide while a window is maximized or
    // fullscreen. Default on when the key is unset.
    readonly property bool intellihide:
        Plasmoid.configuration.intellihide !== false
    property bool maximizedAny: false
    function recountMaximized(exclude) {
        var any = false;
        for (var i = 0; i < maxWatcher.count; i++) {
            var it = maxWatcher.itemAt(i);
            if (it && it !== exclude && it.maxed) { any = true; break; }
        }
        maximizedAny = any;
    }
    // Largest magnification currently in the wave (icons + trash).
    function maxMag() {
        if (!Plasmoid.configuration.magnify || smoothMouseX < -9000) return 1.0;
        var m = 1.0;
        for (var i = 0; i < tasks.count; i++)
            m = Math.max(m, magScale(9 + i * pitch + pitch / 2));
        m = Math.max(m, magScale(9 + tasks.count * pitch + 13 + pitch / 2));
        return m;
    }
    // Pill height grows so the biggest glyph (iconVisual*maxMag,
    // 8px pad top+bottom) always fits INSIDE the glass - no overflow.
    readonly property real pillHeightDyn: 16 + iconVisual * maxMag()
    function magScale(baseCenter) {
        if (!Plasmoid.configuration.magnify || smoothMouseX < -9000) return 1.0;
        var d = smoothMouseX - baseCenter;
        return 1.0 + 0.55 * Math.exp(-(d * d) / (72 * 72));
    }
    function iconFor(appId, decoration) {
        var map = {
            "chess-welcome": "elogos-os", "chess-suite-files": "chess50-files",
            "chess-file-manager": "chess50-files",
            "firefox-esr": "chess50-browser", "chess-suite-terminal": "chess50-terminal",
            "chess-suite-text-editor": "chess50-text-editor",
            "chess-suite-calculator": "chess50-calculator", "chess-suite-notes": "chess50-notes",
            "chess-suite-calendar": "chess50-calendar", "chess-suite-clock": "chess50-clock",
            "chess-suite-paint": "chess50-app-drawing", "chess-suite-image-viewer": "chess50-image-viewer",
            "chess-suite-task-manager": "chess50-task-manager",
            "chess-task-manager": "chess50-task-manager",
            "chess-archive-manager": "chess50-archive-manager",
            "chess-disk-manager": "chess50-disk-manager",
            "chess-media-player": "chess50-media-player",
            "chess-pdf-viewer": "chess50-pdf-viewer",
            "chess-settings": "chess50-settings", "chess-updater": "chess50-software-updater",
            "org.kde.konsole": "chess50-terminal", "calamares": "elogos-os",
            "org.kde.spectacle": "chess50-screenshot", "spectacle": "chess50-screenshot",
            "org.kde.discover": "chess50-app-store", "goose-terminal": "chess50-terminal",
            "goose-text-editor": "chess50-text-editor", "chess-windows-android": "chess50-windows-apps",
            "systemsettings": "chess50-settings", "org.kde.dolphin": "chess50-files"
        };
        var id = (appId || "").split("/").pop().replace(/\.desktop$/, "");
        return "file:///usr/share/icons/ChessOS/128x128/apps/" + (map[id] || "elogos-os") + ".png";
    }
    Plasma5Support.DataSource {
        id: exec; engine: "executable"; connectedSources: []
        onNewData: (src, data) => disconnectSource(src)
        function run(cmd) { connectSource(cmd); }
    }
    TaskManager.TasksModel {
        id: tasks
        sortMode: TaskManager.TasksModel.SortManual
        groupMode: TaskManager.TasksModel.GroupApplications
        separateLaunchers: false; launchInPlace: true
        filterByVirtualDesktop: false; filterByScreen: false; filterByActivity: false
        launcherList: Plasmoid.configuration.launchers.length > 0
            ? Plasmoid.configuration.launchers
            : ["applications:chess-welcome.desktop",
               "applications:chess-suite-files.desktop",
               "applications:firefox-esr.desktop",
               "applications:chess-suite-terminal.desktop",
               "applications:chess-suite-text-editor.desktop",
               "applications:chess-suite-calculator.desktop",
               "applications:chess-suite-notes.desktop",
               "applications:chess-settings.desktop",
               "applications:chess-updater.desktop"]
        onLauncherListChanged: {
            if (JSON.stringify(launcherList) !== JSON.stringify(Plasmoid.configuration.launchers))
                Plasmoid.configuration.launchers = launcherList;
        }
    }
    // Intellihide watcher: any maximized/fullscreen window.
    Repeater {
        id: maxWatcher
        model: tasks
        delegate: Item {
            required property var model
            readonly property bool maxed: model.IsMaximized === true
                || model.IsFullScreen === true
            onMaxedChanged: root.recountMaximized(null)
            Component.onCompleted: root.recountMaximized(null)
            Component.onDestruction: root.recountMaximized(this)
        }
    }
    // Preferred width reserves magnification growth (+96) inside the
    // invisible fit-content panel; the visible pill hugs the row.
    readonly property int pillWidth: (tasks.count + 1) * pitch + 31 + 96
    Layout.preferredWidth: pillWidth
    Layout.preferredHeight: pillHeight + labelSpace
    Layout.minimumWidth: pillWidth; Layout.maximumWidth: pillWidth
    Layout.minimumHeight: pillHeight + labelSpace
    Layout.maximumHeight: pillHeight + labelSpace
    implicitWidth: pillWidth; implicitHeight: pillHeight + labelSpace
    Timer { id: leaveTimer; interval: 70; onTriggered: { if (!root.pillHovered) root.clearMouse(); } }

    compactRepresentation: Item {
        implicitWidth: root.pillWidth
        implicitHeight: root.pillHeight + root.labelSpace
        Rectangle { // soft drop shadow (no GraphicalEffects in Plasma6 QML)
            anchors.horizontalCenter: pill.horizontalCenter
            anchors.top: pill.top; anchors.topMargin: 7
            width: pill.width - 6; height: pill.height - 4; radius: 21
            color: Qt.rgba(0, 0, 0, 0.42)
        }
        Rectangle {
            id: pill
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            // Slide-up entrance on login (starts below the panel),
            // then intellihide: maximized/fullscreen window + no
            // hover + no menu open slides the pill down leaving a
            // 6px peek strip; hovering the strip reveals it.
            property bool entered: false
            property bool entranceDone: false
            Component.onCompleted: entered = true
            Timer { interval: 650; running: true
                onTriggered: pill.entranceDone = true }
            readonly property bool dockHidden: root.intellihide
                && root.maximizedAny && root.mouseX < -9000
                && !root.pillHovered
                && !ctxMenu.visible && !trashMenu.visible
            anchors.bottomMargin: !entered ? -90
                : dockHidden ? -(root.pillHeightDyn - 6) : 2
            Behavior on anchors.bottomMargin {
                NumberAnimation { duration: pill.entranceDone ? 280 : 520
                    easing.type: Easing.OutCubic } }
            width: row.implicitWidth + 18; height: root.pillHeightDyn
            radius: 24
            clip: false
            // LIQUID GLASS body: near-clear pale tint (alpha .16-.30)
            // so blurred wallpaper colour shows through, unlike the
            // v23 dark smoked pill (alpha .58-.66).
            gradient: Gradient {
                GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.30 * root.glassFactor) }
                GradientStop { position: 0.35; color: Qt.rgba(0.85, 0.92, 1, 0.16 * root.glassFactor) }
                GradientStop { position: 0.75; color: Qt.rgba(0.70, 0.82, 1, 0.20 * root.glassFactor) }
                GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, 0.26 * root.glassFactor) }
            }
            border.color: Qt.rgba(1, 1, 1, 0.55); border.width: 1
            MouseArea { // whole-pill hover: side padding, separator
                // and the grown top strip keep magnification alive
                // instead of collapsing it; per-cell areas above
                // take over on the icons themselves.
                id: pillHover
                anchors.fill: parent; hoverEnabled: true
                acceptedButtons: Qt.NoButton
                function baseX(mx) { // pill coords -> base coords
                    return mx - (pill.width
                        - ((tasks.count + 1) * root.pitch + 31)) / 2;
                }
                onEntered: {
                    leaveTimer.stop(); root.pillHovered = true;
                    if (!root.cellHovered) {
                        root.hoverIndex = -1;
                        root.setMouse(baseX(pillHover.mouseX));
                    }
                }
                onExited: { root.pillHovered = false; leaveTimer.restart(); }
                onPositionChanged: (mouse) => {
                    leaveTimer.stop();
                    if (!root.cellHovered) root.setMouse(baseX(mouse.x));
                }
            }
            // specular top band: bright glass lip catching light
            Rectangle { anchors.top: parent.top; anchors.topMargin: 1
                anchors.horizontalCenter: parent.horizontalCenter
                width: parent.width - 36; height: 14; radius: 7
                gradient: Gradient {
                    GradientStop { position: 0; color: Qt.rgba(1,1,1,0.50) }
                    GradientStop { position: 1; color: Qt.rgba(1,1,1,0.0) }
                } }
            // top refraction line
            Rectangle { anchors.top: parent.top; anchors.topMargin: 1
                anchors.horizontalCenter: parent.horizontalCenter
                width: parent.width - 42; height: 1; radius: 1
                color: Qt.rgba(1, 1, 1, 0.85) }
            // bottom caustic refraction line
            Rectangle { anchors.bottom: parent.bottom; anchors.bottomMargin: 1
                anchors.horizontalCenter: parent.horizontalCenter
                width: parent.width - 56; height: 1; radius: 1
                color: Qt.rgba(1, 1, 1, 0.45) }
            // side refraction edges
            Rectangle { anchors.left: parent.left; anchors.leftMargin: 1
                anchors.verticalCenter: parent.verticalCenter
                width: 1; height: parent.height - 28; radius: 1
                color: Qt.rgba(1, 1, 1, 0.40) }
            Rectangle { anchors.right: parent.right; anchors.rightMargin: 1
                anchors.verticalCenter: parent.verticalCenter
                width: 1; height: parent.height - 28; radius: 1
                color: Qt.rgba(1, 1, 1, 0.40) }
            // mouse-following sheen (liquid highlight under cursor)
            Rectangle { id: sheen
                width: 150; height: parent.height; radius: 24
                x: root.smoothMouseX < -9000 ? -200
                   : Math.max(0, Math.min(parent.width - 150,
                       root.smoothMouseX - 66 + (parent.width
                           - ((tasks.count + 1) * root.pitch + 31)) / 2))
                opacity: root.mouseX < -9000 ? 0 : 1
                Behavior on opacity { NumberAnimation { duration: 180 } }
                gradient: Gradient { orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: Qt.rgba(1,1,1,0.0) }
                    GradientStop { position: 0.5; color: Qt.rgba(1,1,1,0.22) }
                    GradientStop { position: 1; color: Qt.rgba(1,1,1,0.0) }
                } }
            RowLayout {
                id: row
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                height: root.pillHeight
                spacing: 0
                Repeater {
                    model: tasks
                    delegate: Item {
                        id: cellItem
                        required property int index
                        required property var model
                        readonly property real baseCenter: 9 + index * root.pitch + root.pitch / 2
                        readonly property real mag: root.magScale(baseCenter)
                        property bool isWindow: model.IsWindow === true
                        onIsWindowChanged: if (isWindow) { bounce.stop(); icon.bounceY = 0; }
                        Layout.preferredWidth: root.pitch * (1 + (mag - 1) * 0.82)
                        Layout.preferredHeight: root.pillHeight
                        Image {
                            id: icon
                            width: root.iconVisual * 79 / 52; height: root.iconVisual * 79 / 52
                            sourceSize.width: 160; sourceSize.height: 160
                            fillMode: Image.PreserveAspectFit; smooth: true
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottom: parent.bottom
                            // glyph bottom pad stays 8px at any magnification
                            anchors.bottomMargin: 8 - 13.5 * root.iconVisual / 52 * cellItem.mag + bounceY
                            property real bounceY: 0
                            transformOrigin: Item.Bottom
                            scale: cellItem.mag * (press.pressed ? 0.92 : 1.0)
                            source: root.iconFor(cellItem.model.AppId, cellItem.model.decoration)
                            SequentialAnimation {
                                id: bounce; loops: Animation.Infinite
                                NumberAnimation { target: icon; property: "bounceY"
                                    from: 0; to: 30; duration: 220; easing.type: Easing.OutQuad }
                                NumberAnimation { target: icon; property: "bounceY"
                                    from: 30; to: 0; duration: 340; easing.type: Easing.OutBounce }
                            }
                            Timer { id: bounceCap; interval: 12000
                                onTriggered: { bounce.stop(); icon.bounceY = 0; } }
                        }
                        Rectangle { // running dot: 6px white + dark
                            // rim (4px at 0.55 vanished on clear glass
                            // over light wallpaper)
                            z: 5
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottom: parent.bottom; anchors.bottomMargin: 2
                            width: 6; height: 6; radius: 3
                            color: "white"
                            border.color: Qt.rgba(0, 0, 0, 0.45); border.width: 1
                            opacity: cellItem.model.IsWindow === true
                                ? (cellItem.model.IsActive ? 1.0 : 0.85) : 0
                            Behavior on opacity { NumberAnimation { duration: 200 } }
                            visible: opacity > 0
                        }
                        Rectangle { // name label, fade + rise
                            z: 10
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottom: parent.top
                            anchors.bottomMargin: 6 + (cellItem.mag - 1) * 52
                            width: nameLabel.implicitWidth + 18; height: 25; radius: 8
                            color: Qt.rgba(0.10, 0.12, 0.16, 0.55)
                            border.color: Qt.rgba(1, 1, 1, 0.28); border.width: 1
                            opacity: root.hoverIndex === cellItem.index ? 1 : 0
                            Behavior on opacity { NumberAnimation { duration: 140 } }
                            PlasmaComponents.Label { id: nameLabel; anchors.centerIn: parent
                                text: (cellItem.model.display || "").replace(/\.desktop$/, "")
                                color: "white"; font.pixelSize: 12 }
                        }
                        MouseArea {
                            id: press
                            anchors.fill: parent; hoverEnabled: true
                            preventStealing: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onEntered: { leaveTimer.stop(); root.cellHovered = true; root.hoverIndex = cellItem.index; }
                            onExited: { root.cellHovered = false; leaveTimer.restart(); }
                            onPositionChanged: (mouse) => {
                                root.setMouse(cellItem.baseCenter
                                    + (mouse.x / Math.max(1, cellItem.width) - 0.5) * root.pitch);
                            }
                            onClicked: (mouse) => {
                                var idx = tasks.makeModelIndex(cellItem.index);
                                if (mouse.button === Qt.RightButton) {
                                    ctxMenu.modelIndex = idx;
                                    ctxMenu.isWindow = cellItem.model.IsWindow === true;
                                    ctxMenu.isMinimized = cellItem.model.IsMinimized === true;
                                    ctxMenu.isMaximized = cellItem.model.IsMaximized === true;
                                    ctxMenu.appName = (cellItem.model.display || "App").replace(/\.desktop$/, "");
                                    trashMenu.visible = false; ctxMenu.visualParent = cellItem;
                                    ctxMenu.hasLauncher = cellItem.model.HasLauncher === true;
                                    ctxMenu.launcherUrl = cellItem.model.LauncherUrl || "";
                                    ctxMenu.visible = true;
                                } else if (cellItem.model.IsActive) {
                                    tasks.requestToggleMinimized(idx);
                                } else {
                                    if (cellItem.model.IsWindow !== true) {
                                        bounce.restart(); bounceCap.restart();
                                    }
                                    tasks.requestActivate(idx);
                                }
                            }
                        }
                    }
                }
                Item { // separator
                    Layout.preferredWidth: 13; Layout.preferredHeight: root.pillHeight
                    Rectangle { anchors.centerIn: parent; width: 1; height: 40
                        color: Qt.rgba(1, 1, 1, 0.45) }
                }
                Item { // trash, magnifies in the same wave
                    id: trashCell
                    readonly property real baseCenter:
                        9 + tasks.count * root.pitch + 13 + root.pitch / 2
                    readonly property real mag: root.magScale(baseCenter)
                    Layout.preferredWidth: root.pitch * (1 + (mag - 1) * 0.82)
                    Layout.preferredHeight: root.pillHeight
                    Image {
                        width: root.iconVisual * 79 / 52; height: root.iconVisual * 79 / 52
                        sourceSize.width: 160; sourceSize.height: 160
                        fillMode: Image.PreserveAspectFit; smooth: true
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 8 - 13.5 * root.iconVisual / 52 * trashCell.mag
                        transformOrigin: Item.Bottom
                        scale: trashCell.mag * (trashPress.pressed ? 0.92 : 1.0)
                        source: "file:///usr/share/icons/ChessOS/128x128/apps/chess50-trash.png"
                    }
                    Rectangle { z: 10
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.top
                        anchors.bottomMargin: 6 + (trashCell.mag - 1) * 52
                        width: trashLabel.implicitWidth + 18; height: 25; radius: 8
                        color: Qt.rgba(0.10, 0.12, 0.16, 0.55)
                        border.color: Qt.rgba(1, 1, 1, 0.28); border.width: 1
                        opacity: root.hoverIndex === tasks.count ? 1 : 0
                        Behavior on opacity { NumberAnimation { duration: 140 } }
                        PlasmaComponents.Label { id: trashLabel; anchors.centerIn: parent
                            text: "Trash"; color: "white"; font.pixelSize: 12 } }
                    MouseArea {
                        id: trashPress
                        anchors.fill: parent; hoverEnabled: true
                        preventStealing: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        onEntered: { leaveTimer.stop(); root.cellHovered = true; root.hoverIndex = tasks.count; }
                        onExited: { root.cellHovered = false; leaveTimer.restart(); }
                        onPositionChanged: (mouse) => {
                            root.setMouse(trashCell.baseCenter
                                + (mouse.x / Math.max(1, trashCell.width) - 0.5) * root.pitch);
                        }
                        onClicked: (mouse) => {
                            if (mouse.button === Qt.RightButton) {
                                ctxMenu.visible = false;
                                trashMenu.visualParent = trashCell; trashMenu.visible = true;
                            } else
                                exec.run("chess-suite-files \"$HOME/.local/share/Trash/files\" >/dev/null 2>&1 &");
                        }
                    }
                }
            }
        }
        PlasmaCore.Dialog {
            id: ctxMenu
            property var modelIndex
            property bool isWindow: false
            property bool isMinimized: false
            property bool isMaximized: false
            property string appName: "App"
            property bool hasLauncher: false
            property string launcherUrl: ""
            location: PlasmaCore.Types.BottomEdge
            hideOnWindowDeactivate: true
            mainItem: ColumnLayout {
                spacing: 2; implicitWidth: 220; width: 220
                implicitHeight: ctxMenu.isWindow ? 308 : 124
                PlasmaComponents.Label { text: ctxMenu.appName; font.bold: true
                    Layout.leftMargin: 8; Layout.topMargin: 4 }
                PlasmaComponents.Button { text: ctxMenu.isWindow ? "Show" : "Open"; flat: true
                    Layout.fillWidth: true; Layout.minimumWidth: 200
                    onClicked: { tasks.requestActivate(ctxMenu.modelIndex); ctxMenu.visible = false; } }
                PlasmaComponents.Button { text: "New Window"; flat: true; Layout.fillWidth: true
                    Layout.minimumWidth: 200; visible: ctxMenu.isWindow
                    onClicked: { tasks.requestNewInstance(ctxMenu.modelIndex); ctxMenu.visible = false; } }
                PlasmaComponents.Button { text: ctxMenu.isMinimized ? "Restore" : "Minimize"; flat: true
                    Layout.fillWidth: true; Layout.minimumWidth: 200; visible: ctxMenu.isWindow
                    onClicked: { tasks.requestToggleMinimized(ctxMenu.modelIndex); ctxMenu.visible = false; } }
                PlasmaComponents.Button { text: ctxMenu.isMaximized ? "Unmaximize" : "Maximize"; flat: true
                    Layout.fillWidth: true; Layout.minimumWidth: 200; visible: ctxMenu.isWindow
                    onClicked: { tasks.requestToggleMaximized(ctxMenu.modelIndex); ctxMenu.visible = false; } }
                PlasmaComponents.Button { text: "Keep Above Others"; flat: true; Layout.fillWidth: true
                    Layout.minimumWidth: 200; visible: ctxMenu.isWindow
                    onClicked: { tasks.requestToggleKeepAbove(ctxMenu.modelIndex); ctxMenu.visible = false; } }
                PlasmaComponents.Button { text: ctxMenu.hasLauncher ? "Remove from Dock" : "Keep in Dock"
                    flat: true; Layout.fillWidth: true; Layout.minimumWidth: 200
                    visible: ctxMenu.launcherUrl !== ""
                    onClicked: { if (ctxMenu.hasLauncher) tasks.requestRemoveLauncher(ctxMenu.launcherUrl);
                                 else tasks.requestAddLauncher(ctxMenu.launcherUrl);
                                 ctxMenu.visible = false; } }
                PlasmaComponents.Button { text: "Close Window"; flat: true; Layout.fillWidth: true
                    Layout.minimumWidth: 200; visible: ctxMenu.isWindow
                    onClicked: { tasks.requestClose(ctxMenu.modelIndex); ctxMenu.visible = false; } }
            }
        }
        PlasmaCore.Dialog {
            id: trashMenu
            location: PlasmaCore.Types.BottomEdge
            hideOnWindowDeactivate: true
            mainItem: ColumnLayout {
                spacing: 2; implicitWidth: 190; width: 190; implicitHeight: 124
                PlasmaComponents.Label { text: "Trash"; font.bold: true
                    Layout.leftMargin: 8; Layout.topMargin: 4 }
                PlasmaComponents.Button { text: "Open Trash"; flat: true; Layout.fillWidth: true
                    Layout.minimumWidth: 200
                    onClicked: { exec.run("chess-suite-files \"$HOME/.local/share/Trash/files\" >/dev/null 2>&1 &");
                                 trashMenu.visible = false; } }
                PlasmaComponents.Button { text: "Empty Trash"; flat: true; Layout.fillWidth: true
                    Layout.minimumWidth: 200
                    onClicked: { exec.run("gio trash --empty >/dev/null 2>&1; echo emptied");
                                 trashMenu.visible = false; } }
            }
        }
    }
    fullRepresentation: compactRepresentation
}
