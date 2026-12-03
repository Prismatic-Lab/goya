#!/usr/bin/env python3
"""Goya 0.3.0 UI run on an emulator: upgrade install over 0.2.0, enable the IME, download the model through the
settings screen, then screenshot the settings screen and every keyboard state (expanded / listening / collapsed /
collapsed-listening) in light and dark mode. Writes shots/apiNN/*.png, log.txt, logcat.txt; exits 1 on a crash."""
import os, re, subprocess, sys, time, xml.etree.ElementTree as ET
API = sys.argv[1] if len(sys.argv) > 1 else "x"
OUT = f"shots/api{API}"
os.makedirs(OUT, exist_ok=True)
PKG = "com.sivr.goya"
LOG = open(f"{OUT}/log.txt", "w")
def log(*a):
    s = " ".join(str(x) for x in a); print(s, flush=True); LOG.write(s + "\n"); LOG.flush()
def sh(cmd, check=False, timeout=120):
    r = subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=timeout)
    if check and r.returncode != 0: log("FAILED:", cmd, r.stdout, r.stderr); raise SystemExit(1)
    return r.stdout + r.stderr
def adb(c, **k): return sh("adb " + c, **k)
def shot(name):
    subprocess.run(f"adb exec-out screencap -p > {OUT}/{name}.png", shell=True, timeout=60)
    log("shot", name)
def dump():
    for i in range(4):
        adb("shell rm -f /sdcard/ui.xml")
        out = adb("shell uiautomator dump /sdcard/ui.xml", timeout=60)
        x = adb("exec-out cat /sdcard/ui.xml")
        if x.strip().startswith("<?xml"):
            try: return ET.fromstring(x.strip())
            except Exception: pass
        log("dump retry", out.strip()[:200]); time.sleep(2)
    return None
def find(root, rid=None, text=None, contains=None):
    if root is None: return None
    for n in root.iter("node"):
        if rid and n.get("resource-id") != f"{PKG}:id/{rid}": continue
        if text and n.get("text") != text: continue
        if contains and contains not in (n.get("text") or ""): continue
        b = re.findall(r"\d+", n.get("bounds"))
        x1, y1, x2, y2 = map(int, b)
        return ((x1 + x2) // 2, (y1 + y2) // 2, (x1, y1, x2, y2))
    return None
def tap(p, label=""):
    if p is None: log("tap: not found", label); return False
    adb(f"shell input tap {p[0]} {p[1]}"); log("tap", label, p[:2]); return True
def tap_id(rid, wait=1.0):
    ok = tap(find(dump(), rid=rid), rid); time.sleep(wait); return ok
def swipe_up(): adb("shell input swipe 540 1900 540 700 400"); time.sleep(1.2)
def swipe_down(): adb("shell input swipe 540 700 540 2000 300"); time.sleep(0.6)
def hide_kb(): adb("shell input keyevent 111"); time.sleep(1)   # ESCAPE hides the IME without leaving the app
def launch():
    adb(f"shell am start -W -S -n {PKG}/.MainActivity"); time.sleep(3)

def keyboard_states(mode):
    root = dump()
    if not tap(find(root, rid="test_field"), "test_field"):
        swipe_up(); swipe_up(); root = dump(); tap(find(root, rid="test_field"), "test_field")
    time.sleep(4)
    root = dump()
    if find(root, rid="kc_mic"):                       # opened collapsed: go to expanded first
        tap(find(root, rid="kc_expand"), "kc_expand"); time.sleep(1.5); root = dump()
    mic = find(root, rid="kb_mic"); coll = find(root, rid="kb_collapse")
    log("kb_mic", mic, "kb_root", find(root, rid="kb_root"))
    shot(f"kb_expanded_{mode}")
    tap(mic, "mic start"); time.sleep(2.0); shot(f"kb_listening_{mode}")
    time.sleep(1.2); shot(f"kb_listening2_{mode}")
    tap(mic, "mic stop"); time.sleep(4)
    shot(f"kb_after_stop_{mode}")
    tap(coll, "collapse"); time.sleep(1.5)
    root = dump()
    cm = find(root, rid="kc_mic"); ce = find(root, rid="kc_expand")
    log("kc_mic", cm, "kb_root", find(root, rid="kb_root"))
    shot(f"kb_collapsed_{mode}")
    tap(cm, "kc_mic start"); time.sleep(2.0); shot(f"kb_collapsed_listening_{mode}")
    tap(cm, "kc_mic stop"); time.sleep(4)
    tap(ce, "expand"); time.sleep(1.5)
    shot(f"kb_reexpanded_{mode}")
    hide_kb()

def main():
    adb("wait-for-device")
    log(adb("shell getprop ro.build.version.release").strip(), adb("shell getprop ro.product.cpu.abilist").strip())
    adb("logcat -c")
    log(adb("install apk/goya-0.2.0.apk", timeout=300).strip())
    r = adb("install -r apk/goya-0.3.0.apk", timeout=300).strip(); log("upgrade:", r)
    if "Success" not in r: log("UPGRADE FAILED"); raise SystemExit(1)
    log(adb(f"shell dumpsys package {PKG} | grep -E 'versionName|versionCode'").strip())
    adb(f"shell pm grant {PKG} android.permission.RECORD_AUDIO")
    adb(f"shell ime enable {PKG}/.ime.GoyaIme"); log(adb(f"shell ime set {PKG}/.ime.GoyaIme").strip())
    adb("shell cmd uimode night no"); time.sleep(2)
    launch()
    shot("settings_top_light_nomodel")
    root = dump()
    tap(find(root, rid="test_field"), "test_field"); time.sleep(4)
    shot("kb_expanded_light_nomodel")
    hide_kb()
    # download the model through the first step's button
    root = dump()
    btn = find(root, rid="step_button")
    tap(btn, "download"); time.sleep(4)
    shot("settings_downloading_light")
    t0 = time.time()
    while time.time() - t0 < 900:
        root = dump()
        if find(root, contains="روی گوشی است"): log("model ready after", int(time.time() - t0), "s"); break
        e = find(root, contains="خطا")
        if e: log("download error visible"); shot("settings_download_error"); break
        time.sleep(8)
    shot("settings_top_light")
    swipe_up(); shot("settings_mid_light")
    swipe_up(); swipe_up(); shot("settings_bottom_light")
    swipe_down(); swipe_down(); swipe_down(); swipe_down()
    keyboard_states("light")
    # dark
    adb("shell cmd uimode night yes"); time.sleep(3)
    launch()
    shot("settings_top_dark")
    swipe_up(); shot("settings_mid_dark")
    swipe_up(); swipe_up(); shot("settings_bottom_dark")
    swipe_down(); swipe_down(); swipe_down(); swipe_down()
    keyboard_states("dark")
    adb("shell cmd uimode night no")
    lc = adb("logcat -d", timeout=120)
    open(f"{OUT}/logcat.txt", "w").write(lc)
    goya = [l for l in lc.splitlines() if "goya" in l.lower() or "AndroidRuntime" in l]
    open(f"{OUT}/logcat_goya.txt", "w").write("\n".join(goya))
    crash = re.search(r"FATAL EXCEPTION[\s\S]{0,400}com\.sivr\.goya", lc)
    log("crash:", bool(crash))
    if crash: raise SystemExit(1)

main()
