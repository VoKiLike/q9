# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Qt 6 smoke test. Run after building the test edition of Q9."""
import ctypes as C
from ctypes import wintypes as W
import os, subprocess, sys
from pathlib import Path
from PySide6.QtWidgets import QApplication,QWidget,QVBoxLayout,QLineEdit,QTextEdit,QPlainTextEdit
from PySide6.QtCore import QTimer
from PySide6.QtCore import QEventLoop
def wait(ms):
    loop=QEventLoop()
    QTimer.singleShot(ms,loop.quit)
    loop.exec()

user=C.WinDLL('user32')
app=QApplication([])
win=QWidget()
win.setWindowTitle("Q9 · Qt")
layout=QVBoxLayout(win)
boxes=[QLineEdit(),QTextEdit(),QPlainTextEdit(),QLineEdit()]
boxes[-1].setEchoMode(QLineEdit.Password)
for b in boxes: layout.addWidget(b)
win.show()
h=int(win.winId())
class Input(C.Structure):
    _fields_=[('type',W.DWORD),('pad',W.DWORD),('vk',W.WORD),('scan',W.WORD),('flags',W.DWORD),
              ('time',W.DWORD),('tag',C.c_size_t),('reserved',C.c_uint64)]
assert C.sizeof(Input)==40
def main():
    agent=subprocess.Popen([str(Path('target/q9-tests/Q9.exe').resolve()),'--tray'],
            env=dict(os.environ,Q9_TEST_PID=str(os.getpid())))
    failed=0
    try:
        wait(1200)
        win.activateWindow()
        foreign=user.GetWindowThreadProcessId(user.GetForegroundWindow(),None)
        own=C.windll.kernel32.GetCurrentThreadId()
        if own!=foreign:
            user.AttachThreadInput(own,foreign,True)
            user.SetForegroundWindow(h)
            user.AttachThreadInput(own,foreign,False)
        for i,b in enumerate(boxes):
            b.setFocus()
            wait(320)
            if user.GetForegroundWindow()!=h or not b.hasFocus():
                raise RuntimeError("lost focus")
            events=(Input*14)()
            for j,c in enumerate('превет '):
                for up in (0,1):
                    events[2*j+up]=Input(type=1,scan=ord(c),flags=4+2*up,tag=0x395451)
            if user.SendInput(14,events,40)!=14:
                raise RuntimeError("SendInput blocked")
            wait(560)
            actual=b.text() if isinstance(b,QLineEdit) else b.toPlainText()
            ok=actual==('превет ' if i==3 else 'привет ')
            print(type(b).__name__, 'password' if i==3 else 'plain', 'PASS' if ok else 'FAIL')
            failed+=not ok
            if user.GetForegroundWindow()!=h or not b.hasFocus():
                raise RuntimeError("lost focus")
            extra='слово ,текст '
            events=(Input*(2*len(extra)))()
            for j,c in enumerate(extra):
                for up in (0,1):
                    events[2*j+up]=Input(type=1,scan=ord(c),flags=4+2*up,tag=0x395451)
            if user.SendInput(len(events),events,40)!=len(events):
                raise RuntimeError("SendInput blocked")
            wait(560)
            actual=b.text() if isinstance(b,QLineEdit) else b.toPlainText()
            ok=actual==('превет слово ,текст ' if i==3 else 'привет слово, текст ')
            print(type(b).__name__,'comma', 'PASS' if ok else 'FAIL')
            failed+=not ok
            if user.GetForegroundWindow()!=h or not b.hasFocus():
                raise RuntimeError("lost focus")
            events=(Input*14)()
            for j,c in enumerate('ghbdtn '):
                for up in (0,1):
                    events[2*j+up]=Input(type=1,scan=ord(c),flags=4+2*up,tag=0x395451)
            if user.SendInput(14,events,40)!=14:
                raise RuntimeError("SendInput blocked")
            wait(560)
            result=b.text() if isinstance(b,QLineEdit) else b.toPlainText()
            ok=result==actual+('ghbdtn ' if i==3 else 'привет ')
            print(type(b).__name__,'layout','PASS' if ok else 'FAIL')
            failed+=not ok
    except Exception as e:
        print(e)
        failed+=1
    finally:
        agent.terminate()
        agent.wait()
        app.exit(failed)
QTimer.singleShot(100,main)
sys.exit(app.exec())
