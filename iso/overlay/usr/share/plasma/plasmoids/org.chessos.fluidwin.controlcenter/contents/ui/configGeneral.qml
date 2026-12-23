import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
Kirigami.FormLayout {
    property alias cfg_showLabels: labels.checked
    property alias cfg_glassOpacity: opacity.value
    QQC2.CheckBox { id: labels; Kirigami.FormData.label: "Show labels" }
    QQC2.SpinBox { id: opacity; from: 40; to: 100; Kirigami.FormData.label: "Glass opacity %" }
}
