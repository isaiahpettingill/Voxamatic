// Voxamatic AssemblyScript SDK. A body ID is one-based. An asset index starts at zero.
@external("env", "vox")
declare function host(op:i32, a:i32, b:i32, c:i32, d:i32, e:i32):i32;

export const UP=1, LEFT=2, DOWN=4, RIGHT=8;
export const X=16, Y=32, A=64, B=128;
export const L1=256, R1=512, START=1024, SELECT=2048;
export const INPUT=1, NORMAL=2, BACKGROUND=3;

export function held(button:i32):bool { return (host(0,0,0,0,0,0) & button) != 0; }
export function pressed(button:i32):bool { return (host(1,0,0,0,0,0) & button) != 0; }
export function watch(slot:i32,value:i32):void { host(39,slot,value,0,0,0); }
export function logValue(tag:i32,value:i32):void { host(38,tag,value,0,0,0); }
export function ticks():i32 { return host(2,0,0,0,0,0); }
export function random(limit:i32):i32 { return limit>0 ? host(11,0,0,0,0,0)%limit : 0; }
export function camera(x:i32,y:i32,z:i32):void { host(9,x,y,z,0,0); }
export function view(yaw:i32,pitch:i32,zoomPercent:i32):void { host(20,yaw,pitch,zoomPercent,0,0); }

export class Body {
  constructor(public id:i32) {}
  get asset():i32 { return host(3,this.id,0,0,0,0)-1; }
  set asset(model:i32) { host(15,this.id,model,0,0,0); }
  get exists():bool { return this.asset>=0; }
  get x():i32 { return host(4,this.id,0,0,0,0); }
  get y():i32 { return host(4,this.id,1,0,0,0); }
  get z():i32 { return host(4,this.id,2,0,0,0); }
  get vx():i32 { return host(12,this.id,0,0,0,0); }
  get vy():i32 { return host(12,this.id,1,0,0,0); }
  get vz():i32 { return host(12,this.id,2,0,0,0); }

  // Absolute heading, then relative quarter turns or mirrors. X=0, Y=1, Z=2.
  face(direction:i32):void { host(21,this.id,direction,0,0,0); }
  turn(quarters:i32=1,axis:i32=1):void { host(22,this.id,axis,quarters,0,0); }
  flip(axis:i32=0):void { host(23,this.id,axis,0,0,0); }
  // Fire from the model center. Returns a shot ID for hit() on later ticks.
  shoot(vx:i32,vy:i32,vz:i32,rgb:i32=0xffcf66):i32 { return host(25,this.id,vx,vy,vz,rgb); }
  play(clip:i32=-1):void { host(30,this.id,clip,0,0,0); }
  teleport(x:i32,y:i32,z:i32):void { host(14,this.id,x,y,z,0); }
  velocity(x:i32,y:i32,z:i32):void { host(5,this.id,x,y,z,0); }
  kick(x:i32,y:i32,z:i32):void { host(5,this.id,x,y,z,1); }
  touching(id:i32=0):bool { return host(10,this.id,id,0,0,0)!=0; }
  remove():void { host(7,this.id,0,0,0,0); }
  follow(x:i32=4,y:i32=5,z:i32=4,lead:i32=110):void { host(17,this.id,x,y,z,lead); }

  // Drive a dynamic body with the d-pad, preserving vertical motion.
  move(speed:i32=24):void {
    const dx=i32(held(RIGHT))-i32(held(LEFT));
    const dz=i32(held(DOWN))-i32(held(UP));
    this.velocity(dx*speed,this.vy,dz*speed);
  }
  jump(power:i32=44):void {
    if (this.touching() && this.vy==0) this.kick(0,power,0);
  }
  strike(x:i32,y:i32,z:i32,radius:i32=4):i32 {
    return host(8,this.id,x,y,z,radius);
  }
  smash(range:i32=17):i32 {
    const target=host(18,this.id,range,0,0,0);
    return target ? host(8,target,3,3,3,16) : 0;
  }
  drop(model:i32):void { queueSpawn(model,this.x+10,this.y+12,this.z,INPUT); }
}

export const player = new Body(1);
export function named(name:string):Body {
  let key:i32=0;
  for(let i=0;i<name.length;i++) key=key*31+name.charCodeAt(i);
  return body(host(37,key,0,0,0,0));
}
export function body(id:i32):Body { return new Body(id); }
export function next(after:i32=0):i32 { return host(13,after,0,0,0,0); }
export function spawn(model:i32,x:i32,y:i32,z:i32,dynamic:bool=true):Body {
  return body(host(6,model,x,y,z,i32(dynamic)));
}
export function queueSpawn(model:i32,x:i32,y:i32,z:i32,priority:i32=NORMAL):void {
  host((priority<<8)|6,model,x,y,z,1);
}
export function text(message:string,x:i32=14,y:i32=12,color:i32=0xffcf66):void {
  for(let i=0;i<message.length;i+=4){
    let word=0;
    for(let j=0;j<4 && i+j<message.length;j++){
      word|=(message.charCodeAt(i+j)&255)<<(8*j);
    }
    host(19,x,y,word,color,0);
    x+=36;
  }
}

// World graphics last one tick. Draw from update().
export function voxel(x:i32,y:i32,z:i32,rgb:i32):void { host(24,x,y,z,rgb,0); }
export function worldText(message:string,x:i32,y:i32,z:i32,rgb:i32=0xffcf66):void {
  for(let i=0;i<message.length;++i) host(28,x+6*i,y,z,message.charCodeAt(i),rgb);
}
export function hit(shot:i32):i32 { return host(26,shot,0,0,0,0); }
export function hitAt(shot:i32,axis:i32):i32 { return host(27,shot,axis,0,0,0); }

export function trajectory(shot:i32,gravity:i32=80,life:i32=180):void { host(29,shot,gravity,life,0,0); }
export function tone(hz:i32,ticks:i32=6,channel:i32=0,mode:i32=2,level:i32=10):void { host(31,channel,hz,ticks,mode,level); }
export function debrisLifetime(ticks:i32):void { host(32,ticks,0,0,0,0); }

// Chip 0..3, lane 0 pulse+sweep, 1 pulse, 2 wave, 3 noise.
export function voice(chip:i32,lane:i32):i32 {
  return chip>=0 && chip<4 && lane>=0 && lane<4 ? chip*4+lane : -1;
}
export function waveSample(chip:i32,index:i32,value:i32):void { host(33,chip,index,value,0,0); }
export function sound(channel:i32,pan:i32=0,envelope:i32=0,sweep:i32=0,period:i32=0):void {
  host(34,channel,pan,envelope,sweep,period);
}
export function music(track:i32=0,loop:bool=true):void { host(35,track,i32(loop),0,0,0); }
export function sfx(instrument:i32,note:i32=60,channel:i32=0,ticks:i32=10,level:i32=10):void {
  host(36,instrument,note,channel,ticks,level);
}
