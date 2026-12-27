"""Pack PNG sizes from the app's vector mark into the Windows executable icon."""
from pathlib import Path
import struct
import subprocess

sizes=(16,20,24,32,40,48,64,128,256)
images=[subprocess.check_output(["rsvg-convert","-w",str(size),"ui/icon.svg"]) for size in sizes]
header=struct.pack("<HHH",0,1,len(sizes))
offset=len(header)+16*len(sizes)
for size,image in zip(sizes,images):
    header+=struct.pack("<BBBBHHII",size%256,size%256,0,0,1,32,len(image),offset)
    offset+=len(image)
Path("ui/app.ico").write_bytes(header+b"".join(images))
