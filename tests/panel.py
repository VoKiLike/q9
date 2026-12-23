"""Interactive Q9 test binary only. Uses a disposable copy with isolated settings."""
import ctypes as c
from ctypes import wintypes as w
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

u = c.WinDLL("user32")
u.SetProcessDPIAware()
u.FindWindowW.restype = u.GetDlgItem.restype = u.GetForegroundWindow.restype = w.HWND
u.SendMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
u.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
u.GetDlgItem.argtypes = [w.HWND, c.c_int]
u.SetForegroundWindow.argtypes = [w.HWND]

def click(h,x,y):
    dpi = u.GetDpiForWindow(h)/96.
    pos = (round(y*dpi)<<16) | round(x*dpi)
    for m in (512,513,514):
        assert u.PostMessageW(h,m,1 if m==513 else 0,pos)
        time.sleep(.05)
    time.sleep(.22)

def wait(f):
    for _ in range(60):
        v=f()
        if v:
            return v
        time.sleep(.1)
    raise RuntimeError("Timeout waiting for "+str(f))

def main():
    source = Path(sys.argv[1] if len(sys.argv)>1 else "target/q9-tests").resolve()
    assert source.name in ("q9-tests","input") and "target" in source.parts
    assert not u.FindWindowW("Q9.Test.Host",None) and not u.FindWindowW("Zed::Window","Q9 · QBiX Team")
    with tempfile.TemporaryDirectory(prefix="q9-panel-") as temp:
        dest=Path(temp)
        for f in ("Q9.exe","Q9Panel.exe"):
            shutil.copyfile(source/f,dest/f)
        for sub in ("fonts","data"):
            shutil.copytree(source/sub,dest/sub)
        cfg=dest/"testing/settings.json"
        cfg.parent.mkdir()
        cfg.write_text('{"Words":"Имя","Theme":"dark","Threshold":9900,"Future":17}',encoding="utf-8")
        def read():
            return json.loads(cfg.read_text(encoding="utf8"))
        q=subprocess.Popen([dest/"Q9.exe","--tray"])
        try:
            host=wait(lambda:u.FindWindowW("Q9.Test.Host",None))
            time.sleep(.45)
            subprocess.run([dest/"Q9.exe"],check=True,timeout=4)
            h=wait(lambda:u.FindWindowW("Zed::Window","Q9 · QBiX Team"))
            pid=w.DWORD()
            u.GetWindowThreadProcessId(h,c.byref(pid))
            assert pid.value!=q.pid
            time.sleep(.7)
            assert u.GetDlgItem(h,9001)
            click(h,790,88)
            assert not read()["Active"] and read()["Threshold"]==9993
            click(h,790,88)
            assert read()["Active"]
            click(h,60,267)
            edit=wait(lambda:u.GetDlgItem(h,9002))
            buf=c.create_unicode_buffer("Омск\r\nКирилл")
            u.SendMessageW(edit,0xb1,0,-1)
            u.SendMessageW(edit,0xc2,1,c.addressof(buf))
            time.sleep(.35)
            assert "Кирилл" in read()["Words"] and read()["Future"]==17
            click(h,60,316)
            assert u.GetDlgItem(h,9003)
            click(h,60,220)
            for x,mode in ((330,0),(510,1),(760,2)):
                click(h,x,180)
                wait(lambda:read().get("LayoutMode")==mode)
            for y,key in ((303,"LayoutSwitch"),(368,"DoubleShift"),(435,"LayoutSound")):
                click(h,820,y)
                wait(lambda:read().get(key)==False)
                click(h,820,y)
                wait(lambda:read().get(key)==True)
            print("Layout modes, language switch, manual shortcut and sound PASS")
            click(h,60,365)
            click(h,512,182)
            assert read()["Theme"]=="light"
            click(h,520,260)
            assert read()["Typeface"]=="rus"
            click(h,720,260)
            assert read()["Typeface"]=="pixel"
            click(h,315,260)
            assert read()["Typeface"]=="geo"
            click(h,520,500)
            assert read()["Threshold"]==9700
            print("Panel, pause, dictionary, exclusions, themes, fonts and settings PASS",flush=True)
            # Test the check button against the real public GitHub channel only on request.
            if "--network" in sys.argv:
                click(h,520,584)
                state=wait(lambda:u.SendMessageW(host,0x8000+17,0,0) in (2,3,4))
                assert u.SendMessageW(host,0x8000+17,0,0) in (2,3)
                print("GitHub update check PASS")
            click(h,75,600)
            wait(lambda:not u.IsWindow(h))
            assert q.poll() is None
            u.PostMessageW(host,0x8000+13,0,0)
            h=wait(lambda:u.FindWindowW("Zed::Window","Q9 · QBiX Team"))
            time.sleep(.6)
            u.PostMessageW(h,16,0,0)
            wait(lambda:not u.IsWindow(h))
            u.PostMessageW(host,0x8000+14,0,0)
            assert q.wait(5)==0
            print("Single instance, hide, reopen, clean shutdown PASS")
        finally:
            if q.poll() is None:
                host=u.FindWindowW("Q9.Test.Host",None)
                if host:
                    u.PostMessageW(host,16,0,0)
                try:q.wait(4)
                except subprocess.TimeoutExpired:q.kill()
            time.sleep(.6)

if __name__=="__main__":
    main()
