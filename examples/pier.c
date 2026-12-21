#include "vox.h"

// The first placement is the player. Walk up to a stack and press K.
void update(void) {
    int keys = held(), taps = pressed(), pace = (keys & L1) ? 40 : 24;
    if (asset(1) != 0) return;
    int x = pos(1,0), y = pos(1,1), z = pos(1,2);
    label(14,12,"PIER  /  K SMASH   L DROP   ENTER RESET",0xffcf66);
    if (y < -60 || (taps & START)) {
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
        for (int id = next_id(1); id; id = next_id(id)) {
            if (asset(id) != 1 && asset(id) != 3) continue;
            int a = pos(id,0)-x, b = pos(id,1)-y, c = pos(id,2)-z;
            if (a > -17 && a < 17 && b > -17 && b < 17 && c > -17 && c < 17 && a*a+b*b+c*c < 17*17 && strike(id,3,3,3,16)) break;
        }
    }
    if (taps & B) spawn(1,x+10,y+12,z,1);
    follow(1,4,5,4,110);
}
