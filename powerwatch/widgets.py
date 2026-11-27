"""Small custom widgets in a dark, Windows 11 style (static, no animations)."""

from __future__ import annotations

from PySide6.QtCore import QRectF, QSize, Qt, Signal
from PySide6.QtGui import QColor, QPainter
from PySide6.QtWidgets import (
    QFrame, QHBoxLayout, QLabel, QSizePolicy, QVBoxLayout, QWidget, QAbstractButton,
)


class ToggleSwitch(QAbstractButton):
    """Pill-shaped on/off switch."""

    def __init__(self, checked: bool = False, parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self.setCheckable(True)
        self.setChecked(checked)
        self.setCursor(Qt.PointingHandCursor)
        self.setFixedSize(QSize(46, 24))

    def paintEvent(self, _event) -> None:  # noqa: N802
        painter = QPainter(self)
        painter.setRenderHint(QPainter.Antialiasing)
        on = self.isChecked()
        track = QColor("#4cc2ff") if on else QColor("#3a3a3a")
        painter.setPen(Qt.NoPen if on else QColor("#8a8a8a"))
        painter.setBrush(track)
        painter.drawRoundedRect(QRectF(1, 1, self.width() - 2, self.height() - 2), 11, 11)
        knob = QColor("#000000") if on else QColor("#d0d0d0")
        painter.setPen(Qt.NoPen)
        painter.setBrush(knob)
        size = 12
        x = self.width() - size - 6 if on else 6
        painter.drawEllipse(QRectF(x, (self.height() - size) / 2, size, size))


class Card(QFrame):
    """A rounded settings row: title + optional description on the left, control on the right."""

    def __init__(self, title: str, description: str = "", control: QWidget | None = None,
                 parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self.setObjectName("card")
        row = QHBoxLayout(self)
        row.setContentsMargins(20, 14, 20, 14)
        row.setSpacing(16)
        text = QVBoxLayout()
        text.setSpacing(3)
        heading = QLabel(title)
        heading.setObjectName("cardTitle")
        text.addWidget(heading)
        if description:
            sub = QLabel(description)
            sub.setObjectName("cardText")
            sub.setWordWrap(True)
            text.addWidget(sub)
        row.addLayout(text, 1)
        if control is not None:
            row.addWidget(control, 0, Qt.AlignVCenter | Qt.AlignRight)
        self.control = control


def section_label(text: str) -> QLabel:
    label = QLabel(text)
    label.setObjectName("section")
    return label


class Stat(QFrame):
    """Big number with a caption, used on the Monitor page."""

    def __init__(self, caption: str, parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self.setObjectName("card")
        self.setSizePolicy(QSizePolicy.Expanding, QSizePolicy.Fixed)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(20, 14, 20, 14)
        layout.setSpacing(2)
        self.caption = QLabel(caption)
        self.caption.setObjectName("cardText")
        self.value = QLabel("—")
        self.value.setObjectName("statValue")
        layout.addWidget(self.caption)
        layout.addWidget(self.value)

    def set_value(self, text: str) -> None:
        self.value.setText(text)
