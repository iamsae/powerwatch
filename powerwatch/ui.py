"""Main window: sidebar navigation, live monitor, and settings pages."""

from __future__ import annotations

import sys
from dataclasses import replace
from pathlib import Path

from PySide6.QtCore import Qt, QUrl
from PySide6.QtGui import QAction, QColor, QDesktopServices, QIcon, QPainter, QPixmap
from PySide6.QtWidgets import (
    QApplication, QComboBox, QFileDialog, QFrame, QHBoxLayout, QHeaderView, QLabel,
    QLineEdit, QMainWindow, QMenu, QMessageBox, QPushButton, QScrollArea, QSlider,
    QSpinBox, QStackedWidget, QSystemTrayIcon, QTableWidget, QTableWidgetItem,
    QVBoxLayout, QWidget, QAbstractItemView,
)

from . import APP_NAME, __version__, autostart, config
from .config import INTERVALS, Settings
from .paths import resource_path
from .sampler import Snapshot
from .theme import STYLE
from .widgets import Card, Stat, ToggleSwitch, section_label
from .worker import SamplerThread

NAV = ("Monitor", "General", "Display", "Logging", "About")
SETTINGS_PAGES = {"General", "Display", "Logging"}


def app_icon() -> QIcon:
    path = resource_path("assets/powerwatch.png")
    if path.exists():
        return QIcon(str(path))
    pixmap = QPixmap(64, 64)
    pixmap.fill(Qt.transparent)
    painter = QPainter(pixmap)
    painter.setRenderHint(QPainter.Antialiasing)
    painter.setBrush(QColor("#4cc2ff"))
    painter.setPen(Qt.NoPen)
    painter.drawRoundedRect(4, 4, 56, 56, 14, 14)
    painter.end()
    return QIcon(pixmap)


def fmt_watts(value: float | None) -> str:
    return "—" if value is None else f"{value:.2f} W"


def scrolling(page: QWidget) -> QScrollArea:
    area = QScrollArea()
    area.setWidgetResizable(True)
    area.setFrameShape(QFrame.NoFrame)
    area.setWidget(page)
    return area


def page_layout(title: str) -> tuple[QWidget, QVBoxLayout]:
    page = QWidget()
    page.setObjectName("content")
    layout = QVBoxLayout(page)
    layout.setContentsMargins(24, 12, 24, 16)
    layout.setSpacing(8)
    heading = QLabel(title)
    heading.setObjectName("title")
    layout.addWidget(heading)
    return page, layout


class MainWindow(QMainWindow):
    def __init__(self, settings: Settings, start_hidden: bool = False) -> None:
        super().__init__()
        self.settings = settings
        self.setWindowTitle(APP_NAME)
        self.setWindowIcon(app_icon())
        self.resize(1040, 700)
        self.setMinimumSize(820, 560)
        self._quitting = False
        self._last: Snapshot | None = None

        root = QWidget()
        root.setObjectName("root")
        self.setCentralWidget(root)
        outer = QHBoxLayout(root)
        outer.setContentsMargins(0, 0, 0, 0)
        outer.setSpacing(0)

        # --- sidebar ---
        sidebar = QWidget()
        sidebar.setObjectName("sidebar")
        sidebar.setFixedWidth(220)
        side = QVBoxLayout(sidebar)
        side.setContentsMargins(10, 16, 10, 12)
        side.setSpacing(4)
        self.nav_buttons: dict[str, QPushButton] = {}
        for name in NAV:
            button = QPushButton(name)
            button.setObjectName("nav")
            button.setCheckable(True)
            button.setCursor(Qt.PointingHandCursor)
            button.clicked.connect(lambda _=False, n=name: self.show_page(n))
            side.addWidget(button)
            self.nav_buttons[name] = button
        side.addStretch(1)
        outer.addWidget(sidebar)

        # --- content ---
        right = QVBoxLayout()
        right.setContentsMargins(0, 0, 0, 0)
        right.setSpacing(0)
        self.stack = QStackedWidget()
        self.pages: dict[str, int] = {}
        builders = {
            "Monitor": self._build_monitor,
            "General": self._build_general,
            "Display": self._build_display,
            "Logging": self._build_logging,
            "About": self._build_about,
        }
        for name in NAV:
            self.pages[name] = self.stack.addWidget(scrolling(builders[name]()) if name != "Monitor" else builders[name]())
        right.addWidget(self.stack, 1)

        # footer (settings pages only)
        self.footer = QWidget()
        footer = QHBoxLayout(self.footer)
        footer.setContentsMargins(24, 8, 24, 16)
        self.saved_label = QLabel("")
        self.saved_label.setObjectName("cardText")
        footer.addWidget(self.saved_label, 1)
        cancel = QPushButton("Cancel")
        cancel.clicked.connect(self.reset_controls)
        save = QPushButton("Save")
        save.setObjectName("primary")
        save.clicked.connect(self.save_settings)
        footer.addWidget(cancel)
        footer.addWidget(save)
        right.addWidget(self.footer)
        outer.addLayout(right, 1)

        self.setStyleSheet(STYLE)
        self.reset_controls()
        self.show_page("Monitor")
        self._build_tray()

        self.worker = SamplerThread(self.settings)
        self.worker.snapshot.connect(self.on_snapshot)
        self.worker.failed.connect(lambda message: self.status.setText(f"Sampling error: {message}"))
        self.worker.start()

        if not start_hidden:
            self.show()

    # ---------------------------------------------------------------- pages
    def _build_monitor(self) -> QWidget:
        page, layout = page_layout("Monitor")
        stats = QHBoxLayout()
        stats.setSpacing(10)
        self.stat_power = Stat("Battery power draw")
        self.stat_percent = Stat("Battery level")
        self.stat_state = Stat("Power source")
        for stat in (self.stat_power, self.stat_percent, self.stat_state):
            stats.addWidget(stat)
        layout.addLayout(stats)

        self.banner = QLabel("")
        self.banner.setObjectName("banner")
        self.banner.setWordWrap(True)
        self.banner.hide()
        layout.addWidget(self.banner)

        layout.addWidget(section_label("Apps using the most power"))
        self.table = QTableWidget(0, 5)
        self.table.setHorizontalHeaderLabels(["App", "Processes", "CPU", "Est. power", "RAM"])
        self.table.verticalHeader().hide()
        self.table.setEditTriggers(QAbstractItemView.NoEditTriggers)
        self.table.setSelectionBehavior(QAbstractItemView.SelectRows)
        self.table.setAlternatingRowColors(True)
        self.table.setShowGrid(False)
        header = self.table.horizontalHeader()
        header.setDefaultAlignment(Qt.AlignLeft | Qt.AlignVCenter)
        header.setSectionResizeMode(0, QHeaderView.Stretch)
        for column in range(1, 5):
            header.setSectionResizeMode(column, QHeaderView.ResizeToContents)
        layout.addWidget(self.table, 1)

        self.status = QLabel("Waiting for first sample…")
        self.status.setObjectName("cardText")
        layout.addWidget(self.status)
        return page

    def _build_general(self) -> QWidget:
        page, layout = page_layout("General")
        layout.addWidget(section_label("Update rate"))
        self.interval_slider = QSlider(Qt.Horizontal)
        self.interval_slider.setRange(0, len(INTERVALS) - 1)
        self.interval_slider.setFixedWidth(200)
        self.interval_label = QLabel()
        self.interval_label.setMinimumWidth(80)
        box = QWidget()
        row = QHBoxLayout(box)
        row.setContentsMargins(0, 0, 0, 0)
        row.addWidget(self.interval_slider)
        row.addWidget(self.interval_label)
        self.interval_slider.valueChanged.connect(
            lambda index: self.interval_label.setText(f"{INTERVALS[index]:g} s"))
        layout.addWidget(Card("Update interval",
                              "How often usage is sampled. Longer intervals use less CPU.", box))

        layout.addWidget(section_label("Behavior"))
        self.t_autostart = ToggleSwitch()
        layout.addWidget(Card("Start with my computer", "Launch PowerWatch automatically when you sign in.",
                              self.t_autostart))
        self.t_minimized = ToggleSwitch()
        layout.addWidget(Card("Start minimized", "Open in the system tray without showing the window.",
                              self.t_minimized))
        self.t_tray = ToggleSwitch()
        layout.addWidget(Card("Keep running in the tray when closed",
                              "Closing the window hides it instead of quitting.", self.t_tray))
        layout.addStretch(1)
        return page

    def _build_display(self) -> QWidget:
        page, layout = page_layout("Display")
        self.t_group = ToggleSwitch()
        layout.addWidget(Card("Group processes by app",
                              "Combine all processes with the same name (e.g. every Chrome process) into one row.",
                              self.t_group))
        self.top_spin = QSpinBox()
        self.top_spin.setRange(1, 100)
        layout.addWidget(Card("Rows shown", "Maximum number of apps listed on the Monitor page.", self.top_spin))

        layout.addWidget(section_label("Power estimate"))
        self.reserve_slider = QSlider(Qt.Horizontal)
        self.reserve_slider.setRange(0, 95)
        self.reserve_slider.setFixedWidth(200)
        self.reserve_label = QLabel()
        self.reserve_label.setMinimumWidth(50)
        box = QWidget()
        row = QHBoxLayout(box)
        row.setContentsMargins(0, 0, 0, 0)
        row.addWidget(self.reserve_slider)
        row.addWidget(self.reserve_label)
        self.reserve_slider.valueChanged.connect(lambda value: self.reserve_label.setText(f"{value}%"))
        layout.addWidget(Card(
            "System reserve",
            "Share of total battery draw assumed to be used by the screen, fans and hardware. "
            "The rest is split between apps by CPU usage.", box))
        layout.addStretch(1)
        return page

    def _build_logging(self) -> QWidget:
        page, layout = page_layout("Logging")
        self.t_log = ToggleSwitch()
        layout.addWidget(Card("Save history to a CSV file",
                              "Appends the top apps from every sample so you can analyse them later.", self.t_log))
        self.log_path = QLineEdit()
        self.log_path.setMinimumWidth(280)
        browse = QPushButton("Browse…")
        browse.clicked.connect(self.browse_log)
        open_folder = QPushButton("Open folder")
        open_folder.clicked.connect(self.open_log_folder)
        box = QWidget()
        row = QHBoxLayout(box)
        row.setContentsMargins(0, 0, 0, 0)
        row.addWidget(self.log_path)
        row.addWidget(browse)
        row.addWidget(open_folder)
        layout.addWidget(Card("History file", "", box))
        layout.addStretch(1)
        return page

    def _build_about(self) -> QWidget:
        page, layout = page_layout("About")
        layout.addWidget(Card(f"{APP_NAME} {__version__}",
                              "Shows your laptop's live battery draw and estimates which apps are responsible. "
                              "Per-app figures are estimates based on CPU usage, not direct measurements."))
        folder = QPushButton("Open settings folder")
        folder.clicked.connect(lambda: QDesktopServices.openUrl(
            QUrl.fromLocalFile(str(Path(config.config_file()).parent))))
        layout.addWidget(Card("Settings location", str(config.config_file()), folder))
        layout.addStretch(1)
        return page

    # ------------------------------------------------------------- settings
    def show_page(self, name: str) -> None:
        self.stack.setCurrentIndex(self.pages[name])
        for key, button in self.nav_buttons.items():
            button.setChecked(key == name)
        self.footer.setVisible(name in SETTINGS_PAGES)
        self.saved_label.setText("")

    def reset_controls(self) -> None:
        s = self.settings
        self.interval_slider.setValue(INTERVALS.index(s.interval))
        self.interval_label.setText(f"{s.interval:g} s")
        self.t_autostart.setChecked(s.start_with_os)
        self.t_minimized.setChecked(s.start_minimized)
        self.t_tray.setChecked(s.close_to_tray)
        self.t_group.setChecked(s.group_by_app)
        self.top_spin.setValue(s.top)
        self.reserve_slider.setValue(s.system_reserve)
        self.reserve_label.setText(f"{s.system_reserve}%")
        self.t_log.setChecked(s.log_enabled)
        self.log_path.setText(s.log_path)
        self.saved_label.setText("")

    def save_settings(self) -> None:
        new = replace(
            self.settings,
            interval=INTERVALS[self.interval_slider.value()],
            start_with_os=self.t_autostart.isChecked(),
            start_minimized=self.t_minimized.isChecked(),
            close_to_tray=self.t_tray.isChecked(),
            group_by_app=self.t_group.isChecked(),
            top=self.top_spin.value(),
            system_reserve=self.reserve_slider.value(),
            log_enabled=self.t_log.isChecked(),
            log_path=self.log_path.text().strip(),
        ).sanitized()
        problems = []
        try:
            autostart.set_enabled(new.start_with_os)
        except Exception as error:
            new.start_with_os = False
            problems.append(f"Could not change start-up setting: {error}")
        if new.log_enabled:
            try:
                Path(new.log_path).parent.mkdir(parents=True, exist_ok=True)
            except OSError as error:
                new.log_enabled = False
                problems.append(f"Cannot use that history location: {error}")
        try:
            config.save(new)
        except OSError as error:
            problems.append(f"Could not save settings: {error}")
        self.settings = new
        self.worker.update_settings(new)
        self.reset_controls()
        if self._last:
            self.render(self._last)
        if problems:
            QMessageBox.warning(self, APP_NAME, "\n\n".join(problems))
        else:
            self.saved_label.setText("Settings saved")

    def browse_log(self) -> None:
        path, _ = QFileDialog.getSaveFileName(self, "History file", self.log_path.text(), "CSV files (*.csv)")
        if path:
            self.log_path.setText(path)

    def open_log_folder(self) -> None:
        folder = Path(self.log_path.text().strip() or self.settings.log_path).parent
        folder.mkdir(parents=True, exist_ok=True)
        QDesktopServices.openUrl(QUrl.fromLocalFile(str(folder)))

    # ----------------------------------------------------------------- data
    def on_snapshot(self, snapshot: Snapshot) -> None:
        self._last = snapshot
        self.render(snapshot)

    def render(self, snap: Snapshot) -> None:
        battery = snap.battery
        self.stat_power.set_value(fmt_watts(battery.watts))
        self.stat_percent.set_value("—" if battery.percent is None else f"{battery.percent:.0f}%")
        if not battery.present:
            self.stat_state.set_value("No battery")
            self.banner.setText("No battery was detected, so power draw can't be measured. "
                                "CPU and memory use are still shown below.")
            self.banner.show()
        else:
            self.stat_state.set_value("On battery" if battery.on_battery else "Plugged in")
            if battery.watts is None:
                reason = ("Unplug the charger to see live power draw."
                          if not battery.on_battery else
                          "This device does not report its power draw, so only CPU use is shown.")
                self.banner.setText(reason)
                self.banner.show()
            else:
                self.banner.hide()

        rows = snap.rows[: self.settings.top]
        self.table.setRowCount(len(rows))
        for index, row in enumerate(rows):
            cells = [
                row.name,
                "" if row.count == 1 else str(row.count),
                f"{row.cpu:.1f}%",
                "—" if row.watts is None else f"{row.watts:.2f} W",
                f"{row.memory:,.0f} MB",
            ]
            for column, text in enumerate(cells):
                item = QTableWidgetItem(text)
                if column:
                    item.setTextAlignment(Qt.AlignRight | Qt.AlignVCenter)
                self.table.setItem(index, column, item)
        self.status.setText(f"Updated {snap.time:%H:%M:%S} · source: {battery.source}")
        self.tray.setToolTip(f"{APP_NAME} — {fmt_watts(battery.watts)}"
                             + ("" if battery.percent is None else f" · {battery.percent:.0f}%"))

    # ----------------------------------------------------------------- tray
    def _build_tray(self) -> None:
        self.tray = QSystemTrayIcon(app_icon(), self)
        self.tray.setToolTip(APP_NAME)
        menu = QMenu()
        show = QAction("Show PowerWatch", self)
        show.triggered.connect(self.bring_to_front)
        quit_action = QAction("Exit", self)
        quit_action.triggered.connect(self.quit_app)
        menu.addAction(show)
        menu.addSeparator()
        menu.addAction(quit_action)
        self.tray_menu = menu
        self.tray.setContextMenu(menu)
        self.tray.activated.connect(
            lambda reason: self.bring_to_front() if reason in (
                QSystemTrayIcon.Trigger, QSystemTrayIcon.DoubleClick) else None)
        if QSystemTrayIcon.isSystemTrayAvailable():
            self.tray.show()

    def bring_to_front(self) -> None:
        self.showNormal()
        self.raise_()
        self.activateWindow()

    def quit_app(self) -> None:
        self._quitting = True
        self.close()

    def closeEvent(self, event) -> None:  # noqa: N802
        if (not self._quitting and self.settings.close_to_tray
                and self.tray.isVisible()):
            self.hide()
            event.ignore()
            return
        self.worker.stop()
        self.tray.hide()
        event.accept()
        QApplication.quit()
