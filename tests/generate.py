def ue(n):
 s=bin(n+1)[2:]
 return '0'*(len(s)-1)+s
def bits(s):
 s+='0'*(-len(s)%8)
 return int(s,2).to_bytes(len(s)//8,'big')
def nal(t,b):
 return b'\x00\x00\x00\x01'+bytes([t])+b.replace(b'\0\0\0',b'\0\0\3\0')
sps=bytes([66,192,31])+bits(ue(0)+ue(0)+ue(2)+ue(1)+'0'+ue(39)+ue(21)+'11001')
pps=bits('1100'+ue(0)*3+'000'+'111'+'1001')
with open('target/test.h264','wb') as f:
 for i in range(80):
  f.write(nal(103,sps)+nal(104,pps))
  hdr=ue(0)+ue(2)+ue(0)+'0000'+ue(i%2)+'00'+ue(0)+ue(1)
  chunk=bits(ue(25))+bytes([80+i])*256+bytes([128])*128
  f.write(nal(101,bits(hdr+ue(25))+chunk[2:]+chunk*879+b'\x80'))
import struct
def chunk(k,d):
 return k+struct.pack('<I',len(d))+d+b'\0'*(len(d)%2)
def group(t,d):
 return chunk(b'LIST',t+d)
frames=[b'\0\0\0\1g'+b for b in open('target/test.h264','rb').read().split(b'\0\0\0\1g')[1:]]
hdr=chunk(b'avih',struct.pack('<14I',40000,0,0,16,len(frames),0,1,0,640,352,0,0,0,0))
sh=chunk(b'strh',struct.pack('<4s4sIHH8I4h',b'vids',b'H264',0,0,0,0,1,25,0,len(frames),0,0xffffffff,0,0,0,640,352))
sf=chunk(b'strf',struct.pack('<IiiHH4sIiiII',40,640,352,1,24,b'H264',640*352*3,0,0,0,0))
idx=[];pos=4;video=[]
for frame in frames:
 idx.append(struct.pack('<4sIII',b'00dc',16,pos,len(frame)))
 video.append(chunk(b'00dc',frame));pos+=len(video[-1])
open('target/test.avi','wb').write(chunk(b'RIFF',b'AVI '+group(b'hdrl',hdr+group(b'strl',sh+sf))+group(b'movi',b''.join(video))+chunk(b'idx1',b''.join(idx))))
