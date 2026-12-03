# Proper zip alignment: pads stored entries via the extra field (like official zipalign)
import sys, zipfile
src, dst = sys.argv[1], sys.argv[2]
zin = zipfile.ZipFile(src)
with open(dst, 'wb') as f:
    zout = zipfile.ZipFile(f, 'w')
    for info in zin.infolist():
        data = zin.read(info.filename)
        ni = zipfile.ZipInfo(info.filename, date_time=(1981,1,1,1,1,2))
        ni.compress_type = info.compress_type
        ni.external_attr = 0
        ni.create_system = 0
        if info.compress_type == zipfile.ZIP_STORED:
            align = 16384 if info.filename.endswith('.so') else 4
            off = f.tell() + 30 + len(info.filename.encode())
            pad = (-off) % align
            ni.extra = b'\x00' * pad
        zout.writestr(ni, data)
    zout.close()
