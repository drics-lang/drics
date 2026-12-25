class Body {
  constructor(x, y, z, vx, vy, vz, mass) {
    this.x = x;
    this.y = y;
    this.z = z;
    this.vx = vx;
    this.vy = vy;
    this.vz = vz;
    this.mass = mass;
  }
}

function bodies() {
  const pi = 3.141592653589793;
  const sm = 4.0 * pi * pi;
  const dp = 365.24;
  return [
    new Body(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, sm),
    new Body(4.84143144246472090, -1.16032004402742839, -0.103622044471123109,
      0.00166007664274403694 * dp, 0.00769901118419740425 * dp,
      -0.0000690460016972063023 * dp, 0.000954791938424326609 * sm),
    new Body(8.34336671824457987, 4.12479856412430479, -0.403523417114321381,
      -0.00276742510726862411 * dp, 0.00499852801234917238 * dp,
      0.0000230417297573763929 * dp, 0.000285885980666130812 * sm),
    new Body(12.8943695621391310, -15.1111514016986312, -0.223307578892655734,
      0.00296460137564761618 * dp, 0.00237847173959480950 * dp,
      -0.0000296589568540237556 * dp, 0.0000436624404335156298 * sm),
    new Body(15.3796971148509165, -25.9193146099879641, 0.179258772950371181,
      0.00268067772490389322 * dp, 0.00162824170038242295 * dp,
      -0.0000951592254519715870 * dp, 0.0000515138902046611451 * sm),
  ];
}

function offsetMomentum(bs) {
  let px = 0.0, py = 0.0, pz = 0.0;
  for (const b of bs) {
    px += b.vx * b.mass;
    py += b.vy * b.mass;
    pz += b.vz * b.mass;
  }
  const sm = bs[0].mass;
  bs[0].vx = 0.0 - px / sm;
  bs[0].vy = 0.0 - py / sm;
  bs[0].vz = 0.0 - pz / sm;
}

function energy(bs) {
  let e = 0.0;
  const n = bs.length;
  for (let i = 0; i < n; i++) {
    const b = bs[i];
    e += 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy + b.vz * b.vz);
    for (let j = i + 1; j < n; j++) {
      const c = bs[j];
      const dx = b.x - c.x;
      const dy = b.y - c.y;
      const dz = b.z - c.z;
      e -= b.mass * c.mass / Math.sqrt(dx * dx + dy * dy + dz * dz);
    }
  }
  return e;
}

function advance(bs, dt) {
  const n = bs.length;
  for (let i = 0; i < n; i++) {
    const b = bs[i];
    for (let j = i + 1; j < n; j++) {
      const c = bs[j];
      const dx = b.x - c.x;
      const dy = b.y - c.y;
      const dz = b.z - c.z;
      const d2 = dx * dx + dy * dy + dz * dz;
      const mag = dt / (d2 * Math.sqrt(d2));
      b.vx -= dx * c.mass * mag;
      b.vy -= dy * c.mass * mag;
      b.vz -= dz * c.mass * mag;
      c.vx += dx * b.mass * mag;
      c.vy += dy * b.mass * mag;
      c.vz += dz * b.mass * mag;
    }
    b.x += dt * b.vx;
    b.y += dt * b.vy;
    b.z += dt * b.vz;
  }
}

function main() {
  const bs = bodies();
  offsetMomentum(bs);
  const e0 = energy(bs);
  for (let s = 0; s < 25000; s++) advance(bs, 0.01);
  const e1 = energy(bs);
  console.log(`${Math.trunc(e0 * 1000000000.0)} ${Math.trunc(e1 * 1000000000.0)}`);
}
main();
