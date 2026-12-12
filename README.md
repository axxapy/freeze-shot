# freeze-shot demo

![The cursor selects a window on the left monitor and drags a region on the right](assets/demo.gif)

This independent branch contains the artwork and generator for the [freeze-shot](https://github.com/axxapy/freeze-shot/tree/master) demo. `demo.c` draws both monitors, their artwork, the pointer and selection effects with Cairo. No desktop capture, display server or freeze-shot installation is involved.

## Rebuild

Run `./render.sh` on a little-endian Linux machine with a C compiler, Bash, pkg-config, Cairo development files, FFmpeg and the Adwaita Sans font. The script builds the renderer in a temporary directory, generates a palette and writes `assets/demo.gif`. The animation is 1280×500 at 25 fps, 210 frames (8.4 seconds), and loops indefinitely.

```sh
./render.sh
git diff --exit-code -- assets/demo.gif
```

The original render used GCC 16.2.1, Cairo 1.18.6 and FFmpeg n9.1 on x86-64 Linux. Font rendering, C library and encoder versions can affect byte-for-byte reproducibility. If you change the canvas size or frame rate in `demo.c`, update the FFmpeg input arguments in `render.sh` too.

To preview a single frame, compile `demo.c` and pass the time in seconds (from 0 up to but not including 8.4). This writes `preview.png` in the current directory.

```sh
cc -O2 demo.c -o /tmp/freeze-shot-demo $(pkg-config --cflags --libs cairo) -lm
/tmp/freeze-shot-demo 6.4
```
