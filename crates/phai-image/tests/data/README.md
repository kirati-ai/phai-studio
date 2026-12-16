Test pictures for phai-image, made with Pillow 12.3 (libpng and libjpeg underneath) from a 37 x 29
pattern (odd sizes, so partial blocks and MCUs are tested). Each `NAME.rgba` is what Pillow
decoded `NAME.png` / `NAME.jpg` to, as RGBA bytes: the reference program's answer.

BMP, ICO, CUR, TIFF, DDS and CMYK JPEG (`w_*`, `w.cur`) are made by `make_wic.py` (`python -I
make_wic.py`: Pillow 12.3 with libtiff, and byte by byte from the formats' documents for the
kinds Pillow does not write), and `wic_decode.ps1` (`powershell -NoProfile -File wic_decode.ps1`)
writes what Windows' own imaging (WIC) decodes each to, `NAME_EXT.rgba`: the pixels Phai Studio's
PictureBox showed before it read pictures with phai-image. The exceptions, with Pillow's pixels:
ICO and CUR (phai-image takes the largest picture, WIC the file's first), CCITT Modified Huffman
TIFF (WIC shows it as its negative; libtiff and Pillow the page) and CMYK (WIC goes through
Windows' own CMYK profile; phai-image has none yet and works it out plainly, as Pillow does).

GIF, WebP, APNG and the metadata samples are made by `make_more.py` (run it here: `python
make_more.py`) with Pillow 12.3: its own GIF and APNG writers and readers, libwebp underneath for
WebP. `NAME_EXT.rgba` is one picture as RGBA bytes; `NAME_EXT.frames` is every frame of an animation
composited on its canvas, each after its delay in ms (4 bytes, little-endian). `srgb.icc` is the
profile the `orient*` files carry (Pillow's sRGB; it holds the day it was made, so those three
files change when the script runs again). Pillow keeps a palette's colour under a GIF's
transparent pixels, browsers 0: the tests compare colour only where alpha is not 0.
