OPENQASM 2.0;
include "qelib1.inc";

gate rotate_all(theta) a,b,c,d {
    ry(theta) a;
    ry(theta) b;
    ry(theta) c;
    ry(theta) d;
}

qreg q[4];
cz q[0],q[1];
rotate_all(0.5) q[0],q[1],q[2],q[3];
cz q[0],q[2];
