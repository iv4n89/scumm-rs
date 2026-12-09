import struct, sys

idx = open('decomp/lfl/decoded/00.LFL', 'rb').read()
magic, nobj = struct.unpack_from('<HH', idx, 0)
p = 4 + nobj
tabs = []
for k in range(4):
    num = idx[p]
    p += 1
    rooms = list(idx[p:p + num])
    p += num
    offs = [struct.unpack_from('<H', idx, p + 2 * i)[0] for i in range(num)]
    p += 2 * num
    tabs.append(list(zip(rooms, offs)))

sid = int(sys.argv[1])
lo = int(sys.argv[2])
hi = int(sys.argv[3])
room, off = tabs[2][sid]
f = open('decomp/lfl/decoded/%02d.LFL' % room, 'rb').read()
ln = struct.unpack_from('<H', f, off)[0]
blk = f[off:off + ln]
print('script', sid, 'file', room, 'off', hex(off), 'len', ln)
for base in range(lo, min(hi, ln), 16):
    chunk = blk[base:base + 16]
    txt = ''.join(chr(c) if 32 <= c < 127 else '.' for c in chunk)
    print('%4d  %-47s  %s' % (base, chunk.hex(' '), txt))
