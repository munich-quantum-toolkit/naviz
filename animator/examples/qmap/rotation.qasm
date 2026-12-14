OPENQASM 2.0;
include "qelib1.inc";

qreg q[4];
cz q[0],q[1];
ry(0.5) q;
rz(0.25) q[2];
cz q[0],q[2];
