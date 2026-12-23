// Chess OS FluidWin Control Center v23 - own QML recreation of
// v23: dialog grows/fades from the icon (240ms OutCubic), icon
// press-squashes. (Notch carries the same controls on the desktop;
// this applet stays for panel use.)
// FluidWin (MIT) centro concept; toggles call real system tools.
// v20 first-click fix: PlasmaCore.Dialog anchored to the icon,
// toggled onClicked (v19 root.expanded onPressed opened on press
// and closed on release/focus, first click appeared eaten).
// Solid #1e1e20 surface, radius 12: no glass here (no-slop;
// liquid glass only dock + notch per Heitik).
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.plasma5support as Plasma5Support
import org.kde.kirigami as Kirigami
PlasmoidItem {
    id: root
    Plasmoid.icon: "chess50-control-center"
    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    toolTipMainText: "Control Center"
    property string statusText: "Chess OS"
    Plasma5Support.DataSource { id: probe; engine: "executable"; connectedSources: []
        onNewData: (src,data)=>{ disconnectSource(src);
            var lines=(data["stdout"]||"").trim().split("\n");
            for (var i=0;i<lines.length;i++) {
                if (lines[i].indexOf("VOL=")===0) root.volValue=parseInt(lines[i].substring(4))||50;
                else if (lines[i].indexOf("BRI=")===0) root.briValue=parseInt(lines[i].substring(4))||80;
                else if (lines[i].indexOf("STATUS=")===0) root.statusText=lines[i].substring(7);
            } }
        function refresh(){ connectSource("echo VOL=$(pactl get-sink-volume @DEFAULT_SINK@ 2>/dev/null | grep -o '[0-9]*%' | head -1 | tr -d %); echo BRI=$(brightnessctl -m 2>/dev/null | cut -d, -f4 | tr -d %); echo \"STATUS=Wi-Fi $(nmcli radio wifi 2>/dev/null || echo n/a) - Bluetooth $(bluetoothctl show 2>/dev/null | grep -q 'Powered: yes' && echo on || echo off) - $(free -m | awk '/^Mem:/{print $7\"MB RAM free\"}')\""); } }
    Plasma5Support.DataSource { id: exec; engine: "executable"; connectedSources: []
        onNewData: (src,data)=>{ disconnectSource(src); root.statusText = (data["stdout"]||"").trim().split("\n").slice(-1)[0] || "Done"; }
        function run(cmd){ connectSource(cmd); } }
    property int volValue: 50
    property int briValue: 80
    compactRepresentation: Item { id: ccCompact; implicitWidth: 30; implicitHeight: 28
        Kirigami.Icon { anchors.centerIn: parent; width: 24; height: 24
            source: "chess50-control-center"; active: ma.containsMouse
            scale: ma.pressed ? 0.88 : 1.0
            Behavior on scale { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } } }
        MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; preventStealing: true
            onClicked: { probe.refresh(); ccDialog.visualParent = ccCompact;
                         ccDialog.visible = !ccDialog.visible; } }
        PlasmaCore.Dialog { id: ccDialog; location: PlasmaCore.Types.TopEdge
            hideOnWindowDeactivate: true
            property real anim: 0
            Behavior on anim { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
            onVisibleChanged: anim = visible ? 1 : 0
            mainItem: Item { implicitWidth: 360; implicitHeight: 544; width: 360; height: 544
                scale: 0.92 + 0.08 * ccDialog.anim
                opacity: ccDialog.anim
                transformOrigin: Item.Top
                Rectangle { anchors.fill: parent; radius: 20
                    gradient: Gradient {
                        GradientStop { position: 0; color: Qt.rgba(1,1,1,0.28) }
                        GradientStop { position: 0.4; color: Qt.rgba(0.75,0.85,1,0.16) }
                        GradientStop { position: 1; color: Qt.rgba(0.08,0.10,0.14,0.42) }
                    }
                    border.color: Qt.rgba(1,1,1,0.50); border.width: 1 }
                ColumnLayout { anchors.fill: parent; anchors.margins: 16; spacing: 10
                    PlasmaComponents.Label { text: "Control Center"; font.bold: true; font.pixelSize: 18; color: "white" }
                    GridLayout { columns: 2; Layout.fillWidth: true; columnSpacing: 10; rowSpacing: 10
                        Repeater { model: [
                            {t:"Wi-Fi", i:"chess50-wi-fi", c:"nmcli radio wifi | grep -q enabled && nmcli radio wifi off || nmcli radio wifi on; nmcli radio wifi"},
                            {t:"Bluetooth", i:"chess50-bluetooth", c:"bluetoothctl show | grep -q 'Powered: yes' && bluetoothctl power off || bluetoothctl power on"},
                            {t:"Dark / Light", i:"chess50-settings-appearance", c:"elogos-theme toggle"},
                            {t:"Settings", i:"chess50-settings", c:"chess-settings >/dev/null 2>&1 & echo Settings"},
                            {t:"Screenshot", i:"chess50-screenshot", c:"spectacle >/dev/null 2>&1 & echo Spectacle"},
                            {t:"Files", i:"chess50-files", c:"chess-suite-files >/dev/null 2>&1 & echo Files"},
                            {t:"Mute", i:"chess50-status-mute", c:"pactl set-sink-mute @DEFAULT_SINK@ toggle; pactl get-sink-mute @DEFAULT_SINK@"},
                            {t:"Airplane", i:"chess50-status-airplane", c:"rfkill toggle all; rfkill list | head -2"}]
                            delegate: QQC2.Button { Layout.fillWidth: true; Layout.preferredHeight: 64
                                text: modelData.t; icon.name: modelData.i
                                onClicked: exec.run(modelData.c) } } }
                    PlasmaComponents.Label { text: "Volume"; color: "white" }
                    QQC2.Slider { Layout.fillWidth: true; from: 0; to: 100; value: root.volValue
                        onMoved: { root.volValue = Math.round(value); exec.run("pactl set-sink-volume @DEFAULT_SINK@ " + Math.round(value) + "%"); } }
                    PlasmaComponents.Label { text: "Brightness"; color: "white" }
                    QQC2.Slider { Layout.fillWidth: true; from: 5; to: 100; value: root.briValue
                        onMoved: { root.briValue = Math.round(value); exec.run("brightnessctl set " + Math.round(value) + "%"); } }
                    RowLayout { Layout.fillWidth: true
                        PlasmaComponents.Button { text: "Search"; Layout.fillWidth: true; onClicked: exec.run("krunner >/dev/null 2>&1 & echo Search") }
                        PlasmaComponents.Button { text: "Overview"; Layout.fillWidth: true; onClicked: exec.run("qdbus6 org.kde.kglobalaccel /component/kwin org.kde.kglobalaccel.Component.invokeShortcut Overview >/dev/null 2>&1 & echo Overview") }
                        PlasmaComponents.Button { text: "Lock"; Layout.fillWidth: true; onClicked: exec.run("loginctl lock-session; echo Locked") } }
                    PlasmaComponents.Label { text: root.statusText; color: "white"; opacity: 0.75
                        Layout.fillWidth: true; elide: Text.ElideRight }
                } } }
    }
    fullRepresentation: compactRepresentation
}
