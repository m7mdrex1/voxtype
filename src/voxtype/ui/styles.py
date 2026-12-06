"""Modern dark QSS stylesheet for VoxType Settings & History UI."""

DARK_STYLESHEET = """
QWidget {
    background-color: #0F1117;
    color: #E5E7EB;
    font-family: "Segoe UI", "Inter", "Ubuntu", sans-serif;
    font-size: 13px;
}

QMainWindow, QDialog {
    background-color: #0F1117;
}

QTabWidget::pane {
    border: 1px solid #1F2430;
    border-radius: 10px;
    background-color: #141821;
    padding: 8px;
}

QTabBar::tab {
    background-color: transparent;
    color: #9CA3AF;
    padding: 9px 18px;
    margin-right: 4px;
    border-top-left-radius: 8px;
    border-top-right-radius: 8px;
    font-weight: 600;
}

QTabBar::tab:selected {
    background-color: #141821;
    color: #FFFFFF;
    border: 1px solid #1F2430;
    border-bottom: 2px solid #6366F1;
}

QTabBar::tab:hover:!selected {
    color: #E5E7EB;
    background-color: #181C26;
}

QGroupBox {
    border: 1px solid #232938;
    border-radius: 10px;
    margin-top: 14px;
    padding: 14px 14px 12px 14px;
    background-color: #181C26;
    font-weight: 600;
    color: #C7D2FE;
}

QGroupBox::title {
    subcontrol-origin: margin;
    left: 12px;
    padding: 0 6px;
}

QLabel {
    background: transparent;
    color: #E5E7EB;
}

QLabel[role="muted"] {
    color: #9CA3AF;
    font-size: 12px;
}

QLabel[role="title"] {
    font-size: 18px;
    font-weight: 700;
    color: #FFFFFF;
}

QLineEdit, QTextEdit, QPlainTextEdit, QComboBox, QListWidget {
    background-color: #0F1117;
    color: #F3F4F6;
    border: 1px solid #2A3142;
    border-radius: 8px;
    padding: 7px 10px;
    selection-background-color: #4F46E5;
}

QLineEdit:focus, QTextEdit:focus, QPlainTextEdit:focus, QComboBox:focus, QListWidget:focus {
    border: 1px solid #6366F1;
}

QComboBox::drop-down {
    border: none;
    width: 24px;
}

QComboBox QAbstractItemView {
    background-color: #141821;
    color: #F3F4F6;
    border: 1px solid #2A3142;
    selection-background-color: #4F46E5;
}

QPushButton {
    background-color: #232938;
    color: #F3F4F6;
    border: 1px solid #2E364A;
    border-radius: 8px;
    padding: 7px 14px;
    font-weight: 600;
}

QPushButton:hover {
    background-color: #2D3548;
    border-color: #3F4A63;
}

QPushButton:pressed {
    background-color: #1E2433;
}

QPushButton[variant="primary"] {
    background-color: #6366F1;
    border: 1px solid #6366F1;
    color: #FFFFFF;
}

QPushButton[variant="primary"]:hover {
    background-color: #4F46E5;
    border-color: #4F46E5;
}

QPushButton[variant="danger"] {
    background-color: #3B1D24;
    border: 1px solid #7F1D1D;
    color: #FCA5A5;
}

QPushButton[variant="danger"]:hover {
    background-color: #54222D;
}

QPushButton[recording="true"] {
    background-color: #4C1D95;
    border: 1px solid #A78BFA;
    color: #FFFFFF;
}

QRadioButton, QCheckBox {
    background: transparent;
    spacing: 8px;
    color: #E5E7EB;
}

QScrollArea {
    border: none;
    background: transparent;
}

QScrollBar:vertical {
    background: #0F1117;
    width: 8px;
    border-radius: 4px;
}

QScrollBar::handle:vertical {
    background: #2D3548;
    min-height: 24px;
    border-radius: 4px;
}

QScrollBar::handle:vertical:hover {
    background: #4B5563;
}

QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {
    height: 0px;
}

QFrame[card="history"] {
    background-color: #181C26;
    border: 1px solid #232938;
    border-radius: 10px;
}
"""
