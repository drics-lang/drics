#[derive(Clone, Copy)]
struct Body {
    x: f64,
    y: f64,
    z: f64,
    vx: f64,
    vy: f64,
    vz: f64,
    mass: f64,
}

fn body(x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, mass: f64) -> Body {
    Body {
        x,
        y,
        z,
        vx,
        vy,
        vz,
        mass,
    }
}

fn bodies() -> Vec<Body> {
    let pi = 3.141592653589793;
    let sm = 4.0 * pi * pi;
    let dp = 365.24;
    vec![
        body(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, sm),
        body(
            4.84143144246472090,
            -1.16032004402742839,
            -0.103622044471123109,
            0.00166007664274403694 * dp,
            0.00769901118419740425 * dp,
            -0.0000690460016972063023 * dp,
            0.000954791938424326609 * sm,
        ),
        body(
            8.34336671824457987,
            4.12479856412430479,
            -0.403523417114321381,
            -0.00276742510726862411 * dp,
            0.00499852801234917238 * dp,
            0.0000230417297573763929 * dp,
            0.000285885980666130812 * sm,
        ),
        body(
            12.8943695621391310,
            -15.1111514016986312,
            -0.223307578892655734,
            0.00296460137564761618 * dp,
            0.00237847173959480950 * dp,
            -0.0000296589568540237556 * dp,
            0.0000436624404335156298 * sm,
        ),
        body(
            15.3796971148509165,
            -25.9193146099879641,
            0.179258772950371181,
            0.00268067772490389322 * dp,
            0.00162824170038242295 * dp,
            -0.0000951592254519715870 * dp,
            0.0000515138902046611451 * sm,
        ),
    ]
}

fn offset_momentum(bs: &mut [Body]) {
    let (mut px, mut py, mut pz) = (0.0, 0.0, 0.0);
    for b in bs.iter() {
        px += b.vx * b.mass;
        py += b.vy * b.mass;
        pz += b.vz * b.mass;
    }
    let sm = bs[0].mass;
    bs[0].vx = 0.0 - px / sm;
    bs[0].vy = 0.0 - py / sm;
    bs[0].vz = 0.0 - pz / sm;
}

fn energy(bs: &[Body]) -> f64 {
    let mut e = 0.0;
    let n = bs.len();
    for i in 0..n {
        let b = bs[i];
        e += 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy + b.vz * b.vz);
        for j in i + 1..n {
            let c = bs[j];
            let dx = b.x - c.x;
            let dy = b.y - c.y;
            let dz = b.z - c.z;
            e -= b.mass * c.mass / (dx * dx + dy * dy + dz * dz).sqrt();
        }
    }
    e
}

fn advance(bs: &mut [Body], dt: f64) {
    let n = bs.len();
    for i in 0..n {
        let mut b = bs[i];
        for j in i + 1..n {
            let c = &mut bs[j];
            let dx = b.x - c.x;
            let dy = b.y - c.y;
            let dz = b.z - c.z;
            let d2 = dx * dx + dy * dy + dz * dz;
            let mag = dt / (d2 * d2.sqrt());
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
        bs[i] = b;
    }
}

fn main() {
    let mut bs = bodies();
    offset_momentum(&mut bs);
    let e0 = energy(&bs);
    let steps = std::hint::black_box(25_000);
    for _ in 0..steps {
        advance(&mut bs, 0.01);
    }
    let e1 = energy(&bs);
    println!(
        "{} {}",
        (e0 * 1000000000.0) as i64,
        (e1 * 1000000000.0) as i64
    );
}
