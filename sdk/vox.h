#ifndef VOX_H
#define VOX_H
// Freestanding wasm32. Import env.vox. No pointers cross the ABI.
extern int vox(int,int,int,int,int,int);
enum { UP=1, LEFT=2, DOWN=4, RIGHT=8, X=16, Y=32, A=64, B=128,
       L1=256, R1=512, START=1024, SELECT=2048 };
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
static inline void label(int x,int y,const char *text,int rgb){
    while (*text) { vox(16,x,y,*text++,rgb,0); x+=9; }
}
static inline int follow(int id,int x,int y,int z,int lead_ms){return vox(17,id,x,y,z,lead_ms);}
static inline int nearest_breakable(int id,int radius){return vox(18,id,radius,0,0,0);}
#endif
