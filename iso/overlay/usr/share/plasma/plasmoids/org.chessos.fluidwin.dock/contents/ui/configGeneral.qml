import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
Kirigami.FormLayout {
    property alias cfg_iconSize: sizeSpin.value
    property alias cfg_glassOpacity: opacitySpin.value
    property alias cfg_magnify: magnifyCheck.checked
    property alias cfg_intellihide: intellihideCheck.checked
    QQC2.SpinBox { id: sizeSpin; Kirigami.FormData.label: "Icon size:"; from: 32; to: 64 }
    QQC2.SpinBox { id: opacitySpin; Kirigami.FormData.label: "Glass opacity %:"; from: 30; to: 100 }
    QQC2.CheckBox { id: magnifyCheck; Kirigami.FormData.label: "Hover magnification:" }
    QQC2.CheckBox { id: intellihideCheck; Kirigami.FormData.label: "Intellihide (hide when window maximized):" }
}
