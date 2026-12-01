# Image fixture provenance

Images from real encoders, 48 × 32 pixels, for `crates/docrs/tests/pdf_images.rs`. The PNG, GIF and BMP cases that cover every colour type, depth and layout are generated in that test instead.

All are made from drawings in `tools/pdf/image_fixtures.swift` (a colour gradient with a dark disc and a white bar; a logo; three frames of a moving square), on macOS 27.0 (26A428):

```sh
swift tools/pdf/image_fixtures.swift OUT
cjpeg -quality 90 OUT/photo.pgm > photo-grey.jpg
cjpeg -quality 90 OUT/photo.ppm > photo-rgb.jpg
cjpeg -quality 90 -progressive OUT/photo.ppm > photo-progressive.jpg
clang tools/pdf/ycck.c -I"$(brew --prefix jpeg-turbo)/include" -L"$(brew --prefix jpeg-turbo)/lib" -ljpeg -o OUT/ycck
OUT/ycck photo-cmyk.jpg photo-ycck.jpg
```

| File | Encoder | What it is |
| -- | -- | -- |
| `photo-grey.jpg` | libjpeg-turbo 3.2.1 `cjpeg` | baseline, one component, JFIF |
| `photo-rgb.jpg` | libjpeg-turbo 3.2.1 `cjpeg` | baseline, three components, JFIF |
| `photo-progressive.jpg` | libjpeg-turbo 3.2.1 `cjpeg -progressive` | progressive (SOF2) |
| `photo-cmyk.jpg` | ImageIO, Generic CMYK | four components with Adobe's APP14 marker (transform 0); its 55 KB ICC profile (APP2) removed, nothing else changed |
| `photo-ycck.jpg` | libjpeg-turbo 3.2.1, `tools/pdf/ycck.c` | `photo-cmyk.jpg`'s stored CMYK values re-encoded as YCCK (Adobe APP14 transform 2), quality 90 |
| `photo-p3.jpg` | ImageIO, Display P3 | an embedded ICC profile |
| `logo.png` | ImageIO | 8-bit RGBA with anti-aliased edges and a half-transparent bar |
| `animated.gif` | ImageIO | three frames, looping |

| File | SHA-256 |
| -- | -- |
| `animated.gif` | `a997974ac52b398d3beca02926401e1853b29e80020267697b8fb116fd916840` |
| `logo.png` | `42daad9717edd8da478dda647528fdc98b404e86dce4f464db751237524ea5b8` |
| `photo-cmyk.jpg` | `1c2324382f79c0d176ac90c2b0954a06f870b0c1ff3c0d213f41f38054640252` |
| `photo-grey.jpg` | `c8e3bd558d18c978057eb4fd3e465a7ab55ed026f8b54f6476ea9f587ba9f53e` |
| `photo-p3.jpg` | `c1fbfa127869b0420fe7421f23565a258bfb05c411d2a2b4c9574665b3e05be5` |
| `photo-progressive.jpg` | `5731c5ca44e91008edc192a9c593f97077a260005447260fa021fe5f9d777bd1` |
| `photo-rgb.jpg` | `c472f91eed76e5a870b63c2524b8d211b06c91b999e6ba2bfb1f022ee2a1e763` |
| `photo-ycck.jpg` | `d03169106b9cf8ae3f9512e79f38529325a7ba84aba9ca7788e32f20979bc288` |

YCCK and CMYK are passed through as `DCTDecode`, which applies the Adobe marker's transform; the system PDF renderer (macOS), a browser PDF engine and pdf.js draw `photo-ycck.jpg` as they draw `photo-cmyk.jpg` (mean channel difference 2–5 of 255, the re-encoding's).

## Reference decodes

`crates/docrs/src/pdf/image/jpeg.rs` compares its decoder with an independent decoder's output, upsampling chroma without smoothing as it does. `photo-restart.jpg` is `photo-rgb.ppm` re-encoded with a restart marker after every MCU.

```sh
djpeg -nosmooth -pnm photo-grey.jpg > photo-grey.pgm
djpeg -nosmooth -pnm photo-rgb.jpg > photo-rgb.ppm
cjpeg -quality 90 -restart 1B photo-rgb.ppm > photo-restart.jpg
djpeg -nosmooth -pnm photo-restart.jpg > photo-restart.ppm
python3 -c "d=open('photo-rgb.ppm','rb').read()[13:]; open('OUT/odd.ppm','wb').write(b'P6\n37 29\n255\n'+b''.join(d[y*144:y*144+111] for y in range(29)))"
cjpeg -quality 90 -sample 2x1 OUT/odd.ppm > photo-422.jpg
cjpeg -quality 90 -sample 1x2 OUT/odd.ppm > photo-440.jpg
djpeg -nosmooth -pnm photo-422.jpg > photo-422.ppm
djpeg -nosmooth -pnm photo-440.jpg > photo-440.ppm
clang tools/pdf/cmykdump.c -I"$(brew --prefix jpeg-turbo)/include" -L"$(brew --prefix jpeg-turbo)/lib" -ljpeg -o OUT/cmykdump
OUT/cmykdump photo-ycck.jpg > photo-ycck.cmyk
```

| File | What it is |
| -- | -- |
| `photo-grey.pgm`, `photo-rgb.ppm`, `photo-restart.ppm` | the JPEG of the same name decoded, as binary PNM |
| `photo-restart.jpg` | baseline, three components, a restart interval of one MCU |
| `photo-422.jpg`, `photo-440.jpg` | baseline, three components, 37 × 29 (the top-left of `photo-rgb.ppm`), chroma halved across (4:2:2) or down (4:4:0) |
| `photo-422.ppm`, `photo-440.ppm` | those decoded, as binary PNM |
| `photo-ycck.cmyk` | `photo-ycck.jpg` decoded to its stored (inverted) CMYK, 4 bytes a pixel, rows from the top |

