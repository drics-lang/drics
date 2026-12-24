#[derive(Debug, Clone, PartialEq)]
struct Pos {
    x: i64,
    y: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct RobotEnd {
    x: i64,
    y: i64,
    heading: Heading,
    blocked: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Heading {
    North,
    East,
    South,
    West,
}

const CLOCKWISE: [Heading; 4] = [Heading::North, Heading::East, Heading::South, Heading::West];

fn run_robot(width: i64, height: i64, obstacles: &[Pos], commands: &str) -> Result<RobotEnd, String> {
    if let Some((i, c)) = commands.chars().enumerate().find(|(_, c)| !"LRFB".contains(*c)) {
        return Err(format!("bad command {} at {}", c, i));
    }
    let (mut x, mut y, mut h, mut blocked) = (0i64, 0i64, 0usize, 0i64);
    for c in commands.chars() {
        match c {
            'L' => h = (h + 3) % 4,
            'R' => h = (h + 1) % 4,
            _ => {
                let (dx, dy) = match CLOCKWISE[h] {
                    Heading::North => (0, 1),
                    Heading::East => (1, 0),
                    Heading::South => (0, -1),
                    Heading::West => (-1, 0),
                };
                let s = if c == 'B' { -1 } else { 1 };
                let (nx, ny) = (x + s * dx, y + s * dy);
                let free = nx >= 0 && nx < width && ny >= 0 && ny < height
                    && !obstacles.iter().any(|p| p.x == nx && p.y == ny);
                if free {
                    x = nx;
                    y = ny;
                } else {
                    blocked += 1;
                }
            }
        }
    }
    Ok(RobotEnd { x, y, heading: CLOCKWISE[h], blocked })
}
