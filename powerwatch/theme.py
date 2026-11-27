"""Dark stylesheet modelled on a Windows 11 settings window."""

STYLE = """
* { font-family: "Segoe UI", "Inter", "Noto Sans", "Helvetica Neue", sans-serif; font-size: 13px; color: #f0f0f0; }
QMainWindow, QWidget#root { background: #202020; }
QWidget#sidebar { background: #202020; }
QWidget#content { background: #202020; }
QScrollArea, QScrollArea > QWidget > QWidget { background: transparent; border: none; }

QPushButton#nav { text-align: left; padding: 11px 16px; border: none; border-radius: 6px; background: transparent; font-size: 13px; }
QPushButton#nav:hover { background: #2c2c2c; }
QPushButton#nav:checked { background: #2f2f2f; border-left: 3px solid #4cc2ff; padding-left: 13px; }

QLabel#title { font-size: 26px; font-weight: 600; }
QLabel#section { font-size: 13px; font-weight: 600; padding: 14px 4px 2px 4px; }
QLabel#cardTitle { font-weight: 600; }
QLabel#cardText { color: #a8a8a8; }
QLabel#statValue { font-size: 24px; font-weight: 600; }
QLabel#banner { background: #3a3220; border: 1px solid #5a4a20; border-radius: 6px; padding: 10px 14px; color: #f5d68a; }

QFrame#card { background: #2b2b2b; border: 1px solid #353535; border-radius: 6px; }
QFrame#card QLabel { background: transparent; }

QPushButton { background: #333333; border: 1px solid #404040; border-radius: 4px; padding: 7px 18px; }
QPushButton:hover { background: #3b3b3b; }
QPushButton:pressed { background: #2a2a2a; }
QPushButton#primary { background: #4cc2ff; color: #000000; border: none; font-weight: 600; }
QPushButton#primary:hover { background: #6bcdff; }
QPushButton:disabled { color: #777777; background: #2a2a2a; }

QComboBox, QSpinBox, QLineEdit { background: #333333; border: 1px solid #404040; border-radius: 4px; padding: 6px 10px; min-width: 150px; }
QComboBox:hover, QSpinBox:hover, QLineEdit:hover { background: #3b3b3b; }
QComboBox::drop-down { border: none; width: 24px; }
QComboBox QAbstractItemView { background: #2b2b2b; border: 1px solid #404040; selection-background-color: #3a3a3a; outline: 0; }

QSlider::groove:horizontal { height: 4px; background: #4a4a4a; border-radius: 2px; }
QSlider::sub-page:horizontal { background: #4cc2ff; border-radius: 2px; }
QSlider::handle:horizontal { background: #4cc2ff; width: 16px; height: 16px; margin: -6px 0; border-radius: 8px; }

QTableWidget { background: #2b2b2b; border: 1px solid #353535; border-radius: 6px; gridline-color: transparent; selection-background-color: #3a3a3a; selection-color: #ffffff; alternate-background-color: #2f2f2f; }
QTableWidget::item { padding: 6px 10px; border: none; }
QHeaderView::section { background: #2b2b2b; color: #a8a8a8; border: none; border-bottom: 1px solid #353535; padding: 8px 10px; font-weight: 600; }
QTableCornerButton::section { background: #2b2b2b; border: none; }

QScrollBar:vertical { background: transparent; width: 10px; margin: 2px; }
QScrollBar::handle:vertical { background: #5a5a5a; border-radius: 3px; min-height: 30px; }
QScrollBar::add-line, QScrollBar::sub-line { height: 0; width: 0; }
QScrollBar::add-page, QScrollBar::sub-page { background: transparent; }

QMenu { background: #2b2b2b; border: 1px solid #404040; padding: 4px; }
QMenu::item { padding: 7px 24px; border-radius: 4px; }
QMenu::item:selected { background: #3a3a3a; }
QToolTip { background: #2b2b2b; color: #f0f0f0; border: 1px solid #404040; }
"""
