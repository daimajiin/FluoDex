
from PySide6.QtWidgets import (
    QFrame, QVBoxLayout, QLabel, QPushButton
)
from PySide6.QtCore import Signal


class Sidebar(QFrame):
    navigation_changed = Signal(int)

    def __init__(self):
        super().__init__()

        self.setObjectName("Sidebar")
        self.setFixedWidth(235)

        layout = QVBoxLayout(self)
        layout.setContentsMargins(17, 25, 17, 20)
        layout.setSpacing(9)

        logo = QLabel("✦ FluoDex")
        logo.setObjectName("Logo")
        layout.addWidget(logo)

        layout.addSpacing(30)

        section = QLabel("LIBRARY")
        section.setObjectName("SectionLabel")
        layout.addWidget(section)

        self.buttons = []

        navigation = [
            ("⌂   Dashboard", 0),
            ("◇   Gallery", 1),
            ("◇   List", 2),
            ("◎   Map", 3),
            ("＋   Add specimen", 4),
            ("◇   Catalog", 5),
        ]

        for title, index in navigation:
            button = QPushButton(title)
            button.setObjectName("NavButton")
            button.setCheckable(True)
            button.setChecked(index == 0)

            button.clicked.connect(
                lambda checked=False, i=index:
                    self.navigate(i)
            )

            self.buttons.append(button)
            layout.addWidget(button)

        layout.addStretch()

        settings = QPushButton("⚙   Settings")
        settings.setObjectName("NavButton")
        settings.clicked.connect(
            lambda: self.navigate(6)
        )
        self.buttons.append(settings)
        layout.addWidget(settings)

        version = QLabel("FLUODEX  ·  1.0.0")
        version.setObjectName("SectionLabel")
        layout.addWidget(version)

    def navigate(self, index):
        self.navigation_changed.emit(index)

        for i, button in enumerate(self.buttons):
            button.setChecked(i == index)

    def select(self, index):
        for i, button in enumerate(self.buttons):
            button.setChecked(i == index)
