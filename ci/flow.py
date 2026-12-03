#!/usr/bin/env python3
"""Goya 0.3.2 UI run on an emulator: upgrade install over 0.3.1 (touchpad moved into the middle of the punctuation row
؟ ! ، [pad] . : ؛, space alone full width), enable the IME, download the model, then
screenshot: settings in English (System = emulator's en-US) and Persian, the keyboard in both UI languages, the cursor
touchpad in use (key + space drag, expanded and compact) in light and dark, the mic states; checks hold-to-repeat
backspace and space still work, and that the touchpad really moved the cursor. Exits 1 on a crash."""
import os, re, subprocess, sys, time, xml.etree.ElementTree as ET
API = sys.argv[1] if len(sys.argv) > 1 else "34"   # Amir 2026-12-03: test on API 34 (Android 14) only
OUT = f"shots/api{API}"
os.makedirs(OUT, exist_ok=True)
PKG = "com.sivr.goya"
LOG = open(f"{OUT}/log.txt", "w")
def log(*a):
    s = " ".join(str(x) for x in a); print(s, flush=True); LOG.write(s + "\n"); LOG.flush()
def sh(cmd, check=False, timeout=120):
    try: r = subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired: log("TIMEOUT:", cmd); return ""
    if check and r.returncode != 0: log("FAILED:", cmd, r.stdout, r.stderr); raise SystemExit(1)
    return r.stdout + r.stderr
def adb(c, **k): return sh("adb " + c, **k)
def shot(name):
    subprocess.run(f"adb exec-out screencap -p > {OUT}/{name}.png", shell=True, timeout=60)
    log("shot", name)
def dump():
    for i in range(2):
        adb("shell rm -f /sdcard/ui.xml")
        out = adb("shell uiautomator dump /sdcard/ui.xml", timeout=25)
        x = adb("exec-out cat /sdcard/ui.xml")
        if x.strip().startswith("<?xml"):
            try: root = ET.fromstring(x.strip())
            except Exception: root = None
            if root is not None:
                anr = [n for n in root.iter("node") if "isn't responding" in (n.get("text") or "")]
                if anr:   # emulator flake (e.g. System UI ANR): press "Wait" and dump again
                    w = [n for n in root.iter("node") if n.get("text") == "Wait"]
                    log("ANR dialog:", anr[0].get("text"))
                    if w:
                        b = list(map(int, re.findall(r"\d+", w[0].get("bounds"))))
                        adb(f"shell input tap {(b[0]+b[2])//2} {(b[1]+b[3])//2}"); time.sleep(2); continue
                return root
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
def kb_shown(): return "mInputShown=true" in adb("shell dumpsys input_method")
def hide_kb():
    # BACK hides the keyboard; only sent while it is shown (otherwise BACK would leave the app)
    for i in range(3):
        if not kb_shown(): return
        adb("shell input keyevent 4"); time.sleep(1.2)
# swipes stay above y=1350 so they never start on the keyboard (whose top is ~1454 when shown)
def swipe_up(): hide_kb(); adb("shell input swipe 540 1300 540 350 400"); time.sleep(1.2)
def swipe_down(): hide_kb(); adb("shell input swipe 540 350 540 1300 300"); time.sleep(0.6)
def launch():
    adb(f"shell am start -W -n {PKG}/.MainActivity"); time.sleep(3)

IME = f"{PKG}/.ime.GoyaIme"
def select_ime():
    for i in range(12):
        lst = adb("shell ime list -a -s")
        adb(f"shell ime enable {IME}"); adb(f"shell ime set {IME}")
        cur = adb("shell settings get secure default_input_method").strip()
        if cur.startswith(PKG): log("ime selected:", cur); return True
        log("ime not yet selectable:", lst.strip().replace("\n", " "), "cur", cur); time.sleep(5)
    return False

def find_scroll(rid):
    for i in range(4):
        p = find(dump(), rid=rid)
        if p and p[2][3] < 1400: return p
        swipe_up()
    return None

DENS = 2.625
def kb_top():
    """Top edge of the keyboard from a screenshot: scan up the x=3 column while the color stays the keyboard's
    surface color (the nav strip below is tinted the same)."""
    subprocess.run(f"adb exec-out screencap -p > /tmp/k.png", shell=True, timeout=60)
    from PIL import Image
    im = Image.open("/tmp/k.png").convert("RGB"); W, H = im.size
    base = im.getpixel((3, H - int(30 * DENS)))
    y = H - int(30 * DENS)
    while y > 0 and im.getpixel((3, y)) == base: y -= 1
    log("kb top y", y + 1, "color", base, "size", W, H)
    return y + 1, W


def motion(kind, x, y):
    r = adb(f"shell input motionevent {kind} {int(x)} {int(y)}")
    if r.strip(): log("motionevent", kind, r.strip()[:200])

def geom():
    top, W = kb_top()
    if (2400 - top) < 100 * DENS:        # opened compact (56 dp bar): expand first
        tap((int(30 * DENS), top + int(28 * DENS)), "kc_expand"); time.sleep(1.5); top, W = kb_top()
    return top, W

def pad_logs():
    lc = adb("logcat -d -s Goya:I", timeout=60)
    return [l for l in lc.splitlines() if "touchpad:" in l]

def field_text():
    r = dump()
    for n in r.iter("node") if r is not None else []:
        if n.get("resource-id") == f"{PKG}:id/test_field": return n.get("text")
    return None

def glide(p0, dx_dp, dy_dp, n):
    """Move a held finger from p0 by (dx, dy) dp in n small steps (relative trackpad travel)."""
    x, y = p0
    for i in range(1, n + 1):
        motion("MOVE", p0[0] + dx_dp * DENS * i / n, p0[1] + dy_dp * DENS * i / n); time.sleep(0.05)
    return (p0[0] + dx_dp * DENS, p0[1] + dy_dp * DENS)

def touchpad_shots(tag):
    """Expanded keyboard: the touchpad key (finger leaves the key and keeps steering), space drag, compact bar key."""
    time.sleep(1.5)
    top, W = geom()
    wdp = W / DENS
    shot(f"kb_expanded_{tag}")
    pk = (W // 2, top + int(224 * DENS))                     # touchpad key: middle of the 7-key punctuation row
    sp = (W // 2, top + int(280 * DENS))                     # space: whole bottom row
    kw = (wdp - 16) / 7
    qk = (int((wdp - 8 - kw / 2) * DENS), top + int(224 * DENS))   # rightmost punctuation key (؟ / ?)
    ck = (int((8 + kw * 2.5) * DENS), top + int(224 * DENS))       # 5th from the right (: )
    t0 = field_text()
    n0 = len(pad_logs())
    motion("DOWN", *pk); time.sleep(0.4)
    shot(f"pad_held_{tag}")
    p = glide(pk, 0, -50, 8); time.sleep(0.4)                # up 50dp (leaves the key): ~2 lines up
    shot(f"pad_up_{tag}")
    p = glide(p, 80, 0, 10); time.sleep(0.4)                 # right 80dp over the punctuation row
    shot(f"pad_right_{tag}")
    p = glide(p, -60, 20, 8); time.sleep(0.3)
    motion("UP", *p); time.sleep(0.8)
    shot(f"pad_after_{tag}")
    # space: sideways drag turns it into the touchpad
    motion("DOWN", *sp); time.sleep(0.1)
    p = glide(sp, -70, 0, 10); time.sleep(0.4)
    shot(f"pad_space_{tag}")
    motion("UP", *p); time.sleep(0.8)
    pl = pad_logs()[n0:]
    t1 = field_text()
    log("touchpad log", tag, pl, "text unchanged:", t0 == t1)
    # quick tap on space still types a space; hold-to-repeat backspace still deletes
    tap(sp, "space"); time.sleep(0.8); t2 = field_text()
    log("space tap:", repr(t1), "->", repr(t2), "OK" if t1 is not None and t2 is not None and len(t2) == len(t1) + 1 else "CHECK")
    tap(qk, "rightmost punct"); time.sleep(0.8); tq = field_text()
    tap(ck, "colon key"); time.sleep(0.8); tc = field_text()
    log("punct keys:", repr(t2), "->", repr(tq), "->", repr(tc))
    shot(f"punct_typed_{tag}")
    bk = (int((wdp - 8 - (wdp - 16 - 132) / 4) * DENS), top + int((6 + 48 + 6 + 31) * DENS))
    motion("DOWN", *bk); time.sleep(1.3); motion("UP", *bk); time.sleep(0.8)
    t3 = field_text(); log("backspace hold:", repr(t2), "->", repr(t3))
    # compact bar touchpad
    coll = (int((8 + (wdp - 16 - 132) / 4) * DENS), top + int(161 * DENS))
    tap(coll, "collapse"); time.sleep(1.5)
    top2, W = kb_top()
    shot(f"kb_collapsed_{tag}")
    kp = (int(130 * DENS), top2 + int(28 * DENS))
    motion("DOWN", *kp); time.sleep(0.1)
    p = glide(kp, -45, 0, 8); time.sleep(0.4)
    shot(f"pad_compact_{tag}")
    motion("UP", *p); time.sleep(0.8)
    log("compact touchpad log", tag, pad_logs()[n0 + len(pl):])
    tap((int(30 * DENS), top2 + int(28 * DENS)), "expand"); time.sleep(1.5)
    return pl

def readme_shots(tag, chip_taps):
    """README pictures: the language chip set to fa (1 tap) or en (2 taps) so the punctuation glyphs match the UI,
    the keyboard at rest, then the touchpad key held and dragged; the chip goes back to auto afterwards."""
    top, W = geom()
    chip = (int(44 * DENS), top + int(30 * DENS))
    for i in range(chip_taps): tap(chip, "lang chip"); time.sleep(0.8)
    time.sleep(0.8); shot(f"readme_kb_{tag}")
    pk = (W // 2, top + int(224 * DENS))
    motion("DOWN", *pk); time.sleep(0.2)
    p = glide(pk, -40, 0, 8); time.sleep(0.5)
    shot(f"readme_pad_{tag}")
    motion("UP", *p); time.sleep(0.8)
    for i in range(3 - chip_taps): tap(chip, "lang chip"); time.sleep(0.8)

def mic_states(tag):
    top, W = geom()
    mic = (W // 2, top + int(126 * DENS))
    tap(mic, "mic start"); time.sleep(2.0); shot(f"kb_listening_{tag}")
    tap(mic, "mic stop"); time.sleep(8)
    shot(f"kb_after_stop_{tag}")

def open_kb():
    dump(); select_ime()
    for i in range(3):
        tap(find_scroll("test_field"), "test_field"); time.sleep(4)
        if kb_shown(): break
        log("keyboard not shown, retry", i + 1)
    log(adb("shell dumpsys input_method | grep -E 'mCurMethodId|mInputShown'").strip())

def set_lang(rid):
    hide_kb()
    p = None
    for i in range(9):
        p = find(dump(), rid=rid)
        if p and p[2][3] < 2250: break
        swipe_up()
    tap(p, rid); time.sleep(3)
    log("ui lang now:", adb(f"shell run-as {PKG} cat shared_prefs/goya.xml | grep ui_lang").strip())

def main():
    adb("wait-for-device")
    log(adb("shell getprop ro.build.version.release").strip(), adb("shell getprop ro.product.cpu.abilist").strip(),
        adb("shell getprop persist.sys.locale").strip(), adb("shell getprop ro.product.locale").strip())
    adb("logcat -c")
    log(adb("install apk/goya-0.3.1.apk", timeout=300).strip())
    r = adb("install -r apk/goya-0.3.2.apk", timeout=300).strip(); log("upgrade:", r)
    if "Success" not in r: log("UPGRADE FAILED"); raise SystemExit(1)
    log(adb(f"shell dumpsys package {PKG} | grep -E 'versionName|versionCode'").strip())
    adb(f"shell pm grant {PKG} android.permission.RECORD_AUDIO")
    select_ime()
    adb("shell cmd uimode night no"); time.sleep(2)
    launch()
    shot("settings_system_top_light")
    root = dump(); btn = find(root, rid="step_button")
    tap(btn, "download"); time.sleep(4)
    t0 = time.time()
    while time.time() - t0 < 900:
        root = dump()
        if find(root, contains="روی گوشی است") or find(root, contains="is on this phone"):
            log("model ready after", int(time.time() - t0), "s"); break
        if find(root, contains="خطا") or find(root, contains="Error:"): log("download error visible"); shot("settings_download_error"); break
        time.sleep(8)
    # English (explicit)
    set_lang("lang_en")
    swipe_down(); swipe_down(); swipe_down(); swipe_down()
    shot("settings_en_top_light")
    swipe_up(); shot("settings_en_mid_light")
    swipe_up(); swipe_up(); shot("settings_en_bottom_light")
    swipe_up(); swipe_up(); swipe_up(); shot("settings_en_language_light")
    swipe_down(); swipe_down(); swipe_down(); swipe_down()
    open_kb()
    adb("shell input text 'Hello%sGoya%skeyboard'"); adb("shell input keyevent 66")
    adb("shell input text 'second%sline%shere'"); adb("shell input keyevent 66")
    adb("shell input text 'third%sline'"); time.sleep(1)
    touchpad_shots("en_light")
    readme_shots("en_light", 2)
    mic_states("en_light")
    hide_kb()
    # Persian
    set_lang("lang_fa")
    swipe_down(); swipe_down(); swipe_down(); swipe_down()
    shot("settings_fa_top_light")
    swipe_up(); swipe_up(); swipe_up(); shot("settings_fa_bottom_light")
    swipe_up(); swipe_up(); swipe_up(); shot("settings_fa_language_light")
    swipe_down(); swipe_down(); swipe_down(); swipe_down()
    open_kb()
    touchpad_shots("fa_light")
    readme_shots("fa_light", 1)
    mic_states("fa_light")
    hide_kb()
    # dark
    adb("shell cmd uimode night yes"); time.sleep(3)
    launch()
    shot("settings_fa_top_dark")
    open_kb()
    touchpad_shots("fa_dark")
    readme_shots("fa_dark", 1)
    hide_kb()
    set_lang("lang_en")
    swipe_down(); swipe_down(); swipe_down(); swipe_down()
    shot("settings_en_top_dark")
    swipe_up(); swipe_up(); swipe_up(); shot("settings_en_bottom_dark")
    swipe_down(); swipe_down(); swipe_down(); swipe_down()
    open_kb()
    touchpad_shots("en_dark")
    readme_shots("en_dark", 2)
    hide_kb()
    # back to System (follows the emulator's English)
    set_lang("lang_system"); swipe_down(); swipe_down(); swipe_down(); swipe_down(); shot("settings_system_top_dark")
    adb("shell cmd uimode night no")
    lc = adb("logcat -d", timeout=120)
    open(f"{OUT}/logcat.txt", "w").write(lc)
    goya = [l for l in lc.splitlines() if "goya" in l.lower() or "AndroidRuntime" in l]
    open(f"{OUT}/logcat_goya.txt", "w").write("\n".join(goya))
    crash = re.search(r"FATAL EXCEPTION[\s\S]{0,400}com\.sivr\.goya", lc)
    log("crash:", bool(crash))
    if crash: raise SystemExit(1)

main()
