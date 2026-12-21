#include "vox.h"

// The first placement is the player. Walk up to a stack and press K.
void input(void) {
    int keys = held(), taps = pressed(), pace = (keys & L1) ? 40 : 24;
    if (asset(1) != 0) return;
    int x = pos(1,0), y = pos(1,1), z = pos(1,2);

    if (taps & START) {
        teleport(1,-4,4,4);
        velocity(1,0,0,0);
        camera(0,6,0);
        return;
    }
    int dx = !!(keys & RIGHT) - !!(keys & LEFT);
    int dz = !!(keys & DOWN) - !!(keys & UP);
    int dy = speed(1,1);
    if ((taps & R1) && contact(1,0) && dy == 0) dy = 44;
    velocity(1, dx*pace, dy, dz*pace);
    if (taps & A) {
        int target = nearest_breakable(1,17);
        if (target) strike(target,3,3,3,16);
    }
    if (taps & B) vx_queue(VX_INPUT,VX_SPAWN,1,x+10,y+12,z,1);
    follow(1,4,5,4,110);
}

void update(void) {
    if (asset(1) != 0) return;
    label(14,12,"PIER  /  K SMASH   L DROP   ENTER RESET",0xffcf66);
    if (pos(1,1)<-60) {
        teleport(1,-4,4,4);
        velocity(1,0,0,0);
        camera(0,6,0);
        return;
    }
    int keys=held(), pace=(keys & L1)?40:24;
    int dx=!!(keys & RIGHT)-!!(keys & LEFT);
    int dz=!!(keys & DOWN)-!!(keys & UP);
    velocity(1,dx*pace,speed(1,1),dz*pace);
    follow(1,4,5,4,110);
}
