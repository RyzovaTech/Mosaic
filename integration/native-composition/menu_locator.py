"""Bounded visual locator for the private native menu acceptance test.

No editor commands are issued here. OCR is a locator only; the actual XTEST
mouse click, original native content change, and topology assertions are still
required. Never interpret a timeout or failed image capture as absence of text.
"""
import csv
import io
import os
import subprocess
import time

def snapshot_words(x,y,w,h,psm):
    if not (0<w<=650 and 0<h<=250 and x>=0 and y>=0):
        raise ValueError("invalid private menu crop")
    return _snapshot_words(x,y,w,h,psm,4)

def snapshot_dialog_words(x,y,w,h):
    """Bounded capture of the actual private synthetic GTK chooser."""
    if not (0<w<=1200 and 0<h<=900 and x>=0 and y>=0):
        raise ValueError("invalid private dialog crop")
    return _snapshot_words(x,y,w,h,11,2)

def _snapshot_words(x,y,w,h,psm,scale):
    # These processes share a small CI runner with the original editors.
    # Limit OpenMP/ImageMagick threads to prevent CPU oversubscription.
    env=dict(os.environ,OMP_THREAD_LIMIT="1",OMP_NUM_THREADS="1",
             MAGICK_THREAD_LIMIT="1",OPENBLAS_NUM_THREADS="1")
    image=subprocess.run(
        ["import","-limit","thread","1","-silent","-window","root","-crop",
         f"{w}x{h}+{x}+{y}","+repage","-resize",f"{scale*100}%","png:-"],
        env=env,check=True,capture_output=True,timeout=20).stdout
    if not image.startswith(b"\x89PNG\r\n\x1a\n"):
        raise RuntimeError("menu capture did not produce PNG")
    started=time.monotonic()
    tsv=subprocess.run(
        ["tesseract","stdin","stdout","-l","eng","--psm",str(psm),"tsv"],
        env=env,input=image,check=True,capture_output=True,timeout=35).stdout.decode()
    reader=csv.DictReader(io.StringIO(tsv),delimiter="\t")
    required={"text","conf","left","top","width","height"}
    if not reader.fieldnames or not required.issubset(reader.fieldnames):
        raise RuntimeError("invalid menu locator TSV")
    words=[(word.casefold(),x+(int(row["left"])+int(row["width"])//2)//scale,
           y+(int(row["top"])+int(row["height"])//2)//scale)
           for row in reader if (word:=row["text"].strip()) and float(row["conf"])>=20]
    if time.monotonic()-started>4:
        print(f"MOSAIC_MENU_LOCATOR_SLOW {time.monotonic()-started:.2f}s crop={w}x{h}",flush=True)
    return words
