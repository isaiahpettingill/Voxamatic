#ifndef VOX_H
#define VOX_H
// Freestanding wasm32. Import env.vox. No pointers cross the ABI.
extern int vox(int,int,int,int,int,int);
enum { UP=1, LEFT=2, DOWN=4, RIGHT=8, X=16, Y=32, A=64, B=128,
       L1=256, R1=512, START=1024, SELECT=2048 };
static inline int named(const char *ascii){unsigned h=0;while(*ascii)h=h*31+(unsigned char)*ascii++;return vox(37,(int)h,0,0,0,0);}
static inline void watch(int slot,int value){vox(39,slot,value,0,0,0);}
static inline void log_value(int tag,int value){vox(38,tag,value,0,0,0);}
static inline int held(void){return vox(0,0,0,0,0,0);}
static inline int pressed(void){return vox(1,0,0,0,0,0);}
static inline int ticks(void){return vox(2,0,0,0,0,0);}
static inline int asset(int id){return vox(3,id,0,0,0,0)-1;}
static inline int pos(int id,int axis){return vox(4,id,axis,0,0,0);}
static inline int velocity(int id,int x,int y,int z){return vox(5,id,x,y,z,0);}
static inline int kick(int id,int x,int y,int z){return vox(5,id,x,y,z,1);}
static inline int spawn(int model,int x,int y,int z,int dynamic){return vox(6,model,x,y,z,dynamic);}
static inline int despawn(int id){return vox(7,id,0,0,0,0);}
static inline int strike(int id,int x,int y,int z,int radius){return vox(8,id,x,y,z,radius);}
static inline void camera(int x,int y,int z){vox(9,x,y,z,0,0);}
static inline int contact(int id,int other){return vox(10,id,other,0,0,0);}
static inline int random_int(void){return vox(11,0,0,0,0,0);}
static inline int speed(int id,int axis){return vox(12,id,axis,0,0,0);}
static inline int next_id(int after){return vox(13,after,0,0,0,0);}
static inline int teleport(int id,int x,int y,int z){return vox(14,id,x,y,z,0);}
static inline int set_asset(int id,int model){return vox(15,id,model,0,0,0);}
static inline int face(int id,int direction){return vox(21,id,direction,0,0,0);}
static inline int turn(int id,int quarters,int axis){return vox(22,id,axis,quarters,0,0);}
static inline int flip(int id,int axis){return vox(23,id,axis,0,0,0);}
static inline void voxel(int x,int y,int z,int rgb){vox(24,x,y,z,rgb,0);}
static inline int shoot(int id,int vx,int vy,int vz,int rgb){return vox(25,id,vx,vy,vz,rgb);}
static inline int hit(int shot){return vox(26,shot,0,0,0,0);}
static inline int hit_at(int shot,int axis){return vox(27,shot,axis,0,0,0);}
static inline void world_text(const char *text,int x,int y,int z,int rgb){
    while (*text) {
        vox(28,x,y,z,(unsigned char)*text++,rgb);
        x+=6;
    }
}
static inline void label(int x,int y,const char *text,int rgb){
    while (*text) {
        unsigned word = 0;
        for (unsigned i=0; i<4 && *text; ++i)
            word |= (unsigned)(unsigned char)*text++ << (8*i);
        vox(19,x,y,(int)word,rgb,0);
        x+=36;
    }
}
static inline int follow(int id,int x,int y,int z,int lead_ms){return vox(17,id,x,y,z,lead_ms);}
static inline int nearest_breakable(int id,int radius){return vox(18,id,radius,0,0,0);}
// Queued writes return acceptance only. Use synchronous calls for results.
enum vx_priority { VX_INPUT=1, VX_NORMAL=2, VX_BACKGROUND=3 };
enum vx_write { VX_MOTION=5, VX_SPAWN=6, VX_DESPAWN=7, VX_STRIKE=8,
                VX_CAMERA=9, VX_TELEPORT=14, VX_SET_ASSET=15, VX_FOLLOW=17, VX_FACE=21, VX_TURN=22, VX_FLIP=23,
                VX_VOXEL=24, VX_SHOOT=25, VX_WORLD_CHAR=28 };
static inline int vx_queue(enum vx_priority priority, enum vx_write op,
                           int a,int b,int c,int d,int e) {
    return vox((priority<<8)|op,a,b,c,d,e);
}
static inline int trajectory(int shot,int gravity,int life){return vox(29,shot,gravity,life,0,0);}
static inline int play_clip(int id,int clip){return vox(30,id,clip,0,0,0);}
static inline int tone(int hz,int ticks,int channel,int mode,int level){return vox(31,channel,hz,ticks,mode,level);}
static inline void debris_lifetime(int ticks){vox(32,ticks,0,0,0,0);}
static inline int voice(int chip,int lane){return chip>=0 && chip<4 && lane>=0 && lane<4 ? chip*4+lane : -1;}
static inline int wave_sample(int chip,int index,int value){return vox(33,chip,index,value,0,0);}
static inline int sound(int channel,int pan,int envelope,int sweep,int period){return vox(34,channel,pan,envelope,sweep,period);}
static inline int music(int track,int loop){return vox(35,track,loop,0,0,0);}
static inline int sfx(int instrument,int note,int channel,int ticks,int level){return vox(36,instrument,note,channel,ticks,level);}
#endif
