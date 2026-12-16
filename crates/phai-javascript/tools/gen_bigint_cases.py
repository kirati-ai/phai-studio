# Writes tests_data/bigint_cases.txt: expected answers for src/bigint.rs, computed
# with Python's own integers (exact) and float() (correctly rounded, ties to even).
# Run: python -I tools/gen_bigint_cases.py   (from the crate folder)
# Format, one case per line, numbers in signed hex unless said:
#   add|sub|mul A B R        divrem A B Q R      pow A E R
#   shl|shr A N R            and|or|xor A B R    not A R
#   asintn|asuintn BITS(dec) A R
#   str RADIX(dec) A TEXT    tof A F64BITS        fromf F64BITS R|none
#   cmpf A F64BITS lt|eq|gt|nan                   wrap A U64(dec) I64(dec)
import math
import os
import random
import struct

random.seed(20261216)
DIG = "0123456789abcdefghijklmnopqrstuvwxyz"
EDGE = [0, 1, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, 0xFFFFFFFE]
lines = []


def hx(v):
    return ("-" if v < 0 else "") + format(abs(v), "x")


def to_radix(v, r):
    if v == 0:
        return "0"
    neg = v < 0
    v = abs(v)
    out = []
    while v:
        v, d = divmod(v, r)
        out.append(DIG[d])
    return ("-" if neg else "") + "".join(reversed(out))


def rnd(maxbits=2000, signed=True):
    r = random.random()
    if r < 0.15:
        bits = random.randint(0, 8)
    elif r < 0.5:
        bits = random.randint(0, 130)
    elif r < 0.88:
        bits = random.randint(0, 600)
    else:
        bits = random.randint(0, maxbits)
    q = random.random()
    if bits == 0:
        v = 0
    elif q < 0.06:
        v = (1 << bits) - 1
    elif q < 0.12:
        v = 1 << (bits - 1)
    elif q < 0.3:
        v = 0
        for i in range((bits + 31) // 32):
            v |= random.choice(EDGE + [random.getrandbits(32)]) << (32 * i)
    else:
        v = random.getrandbits(bits) | (1 << (bits - 1))
    if signed and random.random() < 0.5:
        v = -v
    return v


def tdiv(a, b):
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q


def fbits(f):
    return format(struct.unpack("<Q", struct.pack("<d", f))[0], "016x")


def tofloat(v):
    try:
        return float(v)
    except OverflowError:
        return math.inf if v > 0 else -math.inf


N = 36
for _ in range(N):
    a, b = rnd(), rnd()
    lines.append(f"add {hx(a)} {hx(b)} {hx(a + b)}")
    a, b = rnd(), rnd()
    lines.append(f"sub {hx(a)} {hx(b)} {hx(a - b)}")
for _ in range(N):
    a, b = rnd(1500), rnd(1500)
    lines.append(f"mul {hx(a)} {hx(b)} {hx(a * b)}")
# a few products big enough for Karatsuba (>= 32 limbs on both sides)
for _ in range(6):
    a = random.getrandbits(random.randint(1100, 2400)) | 1
    b = random.getrandbits(random.randint(1100, 2400)) | 1
    if random.random() < 0.5:
        a = -a
    lines.append(f"mul {hx(a)} {hx(b)} {hx(a * b)}")


def divcase(a, b):
    if b == 0:
        b = 1
    q = tdiv(a, b)
    lines.append(f"divrem {hx(a)} {hx(b)} {hx(q)} {hx(a - q * b)}")


for _ in range(70):
    divcase(rnd(), rnd())
# divisor longer than dividend, equal, and the Knuth D corners (built from
# edge limbs, where the quotient estimate needs correcting or adding back)
for _ in range(50):
    nb = random.randint(2, 20)
    b = 0
    for i in range(nb):
        b |= random.choice(EDGE + [random.getrandbits(32)]) << (32 * i)
    b |= random.choice([0x80000000, 0xFFFFFFFF, 1, 0x7FFFFFFF]) << (32 * nb)
    q = 0
    for i in range(random.randint(0, 6)):
        q |= random.choice(EDGE + [random.getrandbits(32)]) << (32 * i)
    r = random.choice([0, 1, b - 1, random.randrange(b)])
    a = b * q + r
    if random.random() < 0.3:
        a, b = b - 1, b
    divcase(a * random.choice([1, -1]), b * random.choice([1, -1]))

for _ in range(40):
    a = rnd(200)
    e = random.randint(0, 25)
    if abs(a).bit_length() * e > 4000:
        e = 4000 // max(1, abs(a).bit_length())
    lines.append(f"pow {hx(a)} {hx(e)} {hx(a ** e)}")
for _ in range(10):
    a = random.choice([2, -2, 3, -3, 4, 1 << 31, -(1 << 33), 7])
    e = random.randint(0, 600)
    lines.append(f"pow {hx(a)} {hx(e)} {hx(a ** e)}")

for _ in range(N):
    a = rnd(800)
    n = random.randint(-900, 900)
    r = a << n if n >= 0 else a >> -n
    lines.append(f"shl {hx(a)} {hx(n)} {hx(r)}")
    a = rnd(800)
    n = random.randint(-900, 900)
    r = a >> n if n >= 0 else a << -n
    lines.append(f"shr {hx(a)} {hx(n)} {hx(r)}")

for _ in range(N):
    a, b = rnd(), rnd()
    lines.append(f"and {hx(a)} {hx(b)} {hx(a & b)}")
    a, b = rnd(), rnd()
    lines.append(f"or {hx(a)} {hx(b)} {hx(a | b)}")
    a, b = rnd(), rnd()
    lines.append(f"xor {hx(a)} {hx(b)} {hx(a ^ b)}")
    a = rnd()
    lines.append(f"not {hx(a)} {hx(~a)}")

for _ in range(N):
    a = rnd(800)
    bits = random.choice([0, 1, 2, 31, 32, 33, 63, 64, 65, random.randint(0, 900)])
    m = a % (1 << bits)
    s = m - (1 << bits) if bits > 0 and m >= (1 << (bits - 1)) else m
    lines.append(f"asintn {bits} {hx(a)} {hx(s)}")
    lines.append(f"asuintn {bits} {hx(a)} {hx(m)}")

for _ in range(N):
    a = rnd(1200)
    lines.append(f"wrap {hx(a)} {a % (1 << 64)} {((a + (1 << 63)) % (1 << 64)) - (1 << 63)}")

for radix in [2, 3, 7, 8, 10, 16, 32, 36]:
    for _ in range(14):
        a = rnd(1200)
        lines.append(f"str {radix} {hx(a)} {to_radix(a, radix)}")

tof_vals = [rnd(1100) for _ in range(80)]
for k in [53, 54, 64, 65, 1023, 1024]:
    for d in [-3, -2, -1, 0, 1, 2, 3]:
        tof_vals.append((1 << k) + d)
# halfway cases: 53 significant bits then exactly one half, or a half plus a tiny bit
for k in [60, 100, 500, 1000]:
    m = random.getrandbits(52) | (1 << 52)
    tof_vals.append(((2 * m + 1) << (k - 54)))
    tof_vals.append(((2 * m + 1) << (k - 54)) + 1)
    tof_vals.append(((2 * m + 1) << (k - 54)) - 1)
top = (1 << 1024) - (1 << 970)  # halfway between the largest double and 2^1024
tof_vals += [top, top - 1, top + 1, -top, (1 << 1024) - 1, 1 << 1100]
for a in tof_vals:
    lines.append(f"tof {hx(a)} {fbits(tofloat(a))}")

for _ in range(60):
    q = random.random()
    if q < 0.4:
        f = struct.unpack("<d", struct.pack("<Q", random.getrandbits(64)))[0]
    elif q < 0.8:
        f = tofloat(rnd(1000))
    else:
        f = random.uniform(-1e6, 1e6)
    r = hx(int(f)) if (math.isfinite(f) and f.is_integer()) else "none"
    lines.append(f"fromf {fbits(f)} {r}")
for f in [0.0, -0.0, 0.5, -0.5, 1.0, -1.0, 5e-324, 2.0 ** 53, 2.0 ** 53 + 2, 1.7976931348623157e308,
          -1.7976931348623157e308, math.inf, -math.inf, math.nan, 4503599627370495.5]:
    r = hx(int(f)) if (math.isfinite(f) and f.is_integer()) else "none"
    lines.append(f"fromf {fbits(f)} {r}")


def cmpline(a, f):
    if math.isnan(f):
        r = "nan"
    else:
        r = "gt" if a > f else ("lt" if a < f else "eq")
    lines.append(f"cmpf {hx(a)} {fbits(f)} {r}")


for _ in range(90):
    a = rnd(1100)
    f = tofloat(a)
    q = random.random()
    if q < 0.25:
        pass
    elif q < 0.45:
        f = math.nextafter(f, math.inf)
    elif q < 0.65:
        f = math.nextafter(f, -math.inf)
    elif q < 0.75:
        f = f + 0.5 if abs(f) < 1e15 else f
    elif q < 0.85:
        f = -f
    else:
        f = struct.unpack("<d", struct.pack("<Q", random.getrandbits(64)))[0]
    cmpline(a, f)
for a in [0, 1, -1, (1 << 53) + 1, -((1 << 53) + 1), top, 1 << 1024, -(1 << 1024), 1 << 2000]:
    for f in [math.inf, -math.inf, math.nan, 0.0, -0.0, 0.5, -0.5, 2.0 ** 53, -(2.0 ** 53),
              1.7976931348623157e308, -1.7976931348623157e308, 5e-324, -5e-324]:
        cmpline(a, f)

os.makedirs("tests_data", exist_ok=True)
with open("tests_data/bigint_cases.txt", "w", newline="\n") as fh:
    fh.write("\n".join(lines) + "\n")
print(len(lines), "cases", os.path.getsize("tests_data/bigint_cases.txt"), "bytes")
