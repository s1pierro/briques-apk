//! Les slots d'une brique : leur orientation (quaternions x, y, z, w, comme
//! three.js) et ce dont l'édition des slots a besoin.

use crate::modele::Slot;

pub type Quat = [f64; 4];

pub const DROIT: Quat = [0.0, 0.0, 0.0, 1.0];

/// Le produit `a ⊗ b` : la rotation `b`, puis `a`.
pub fn produit(a: Quat, b: Quat) -> Quat {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// La rotation de `degres` autour de l'axe `axe` (0 : X, 1 : Y, 2 : Z) de la brique.
pub fn autour(axe: usize, degres: f64) -> Quat {
    let h = degres.to_radians() / 2.0;
    let mut q = [0.0, 0.0, 0.0, h.cos()];
    q[axe] = h.sin();
    q
}

/// Un nombre sans le bruit des calculs : 0, les entiers et les demis restent exacts.
fn propre(x: f64) -> f64 {
    let d = (2.0 * x).round();
    if (2.0 * x - d).abs() < 1e-12 { d / 2.0 + 0.0 } else { x }
}

/// Le quaternion normé, nettoyé, et de partie réelle positive (q et -q tournent
/// de la même façon).
pub fn normer(q: Quat) -> Quat {
    let n = q.iter().map(|x| x * x).sum::<f64>().sqrt();
    if n < 1e-12 {
        return DROIT;
    }
    let s = if q[3] < -1e-12 { -1.0 } else { 1.0 };
    q.map(|c| propre(c * s / n))
}

/// `v` tourné par `q`.
pub fn tourner(q: Quat, v: [f64; 3]) -> [f64; 3] {
    let n = q.iter().map(|x| x * x).sum::<f64>().sqrt();
    let [x, y, z, w] = if n > 1e-12 { q.map(|c| c / n) } else { DROIT };
    let u = [x, y, z];
    let croix = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let t = croix(u, v).map(|c| 2.0 * c);
    let c = croix(u, t);
    std::array::from_fn(|i| v[i] + w * t[i] + c[i])
}

/// Une direction en clair : « +Z », sinon ses composantes.
pub fn direction(d: [f64; 3]) -> String {
    for (i, nom) in ["X", "Y", "Z"].iter().enumerate() {
        if (d[i].abs() - 1.0).abs() < 1e-9 {
            return format!("{}{nom}", if d[i] > 0.0 { "+" } else { "−" });
        }
    }
    let c = |x: f64| {
        let s = format!("{:.3}", x);
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" { "0".to_string() } else { s.replace('.', ",") }
    };
    format!("({} ; {} ; {})", c(d[0]), c(d[1]), c(d[2]))
}

/// L'orientation d'un slot en clair : où pointent ses axes dans la brique.
pub fn orientation(q: Quat) -> String {
    let axes: Vec<[f64; 3]> = (0..3).map(|i| tourner(q, std::array::from_fn(|j| if i == j { 1.0 } else { 0.0 }))).collect();
    if (0..3).all(|i| (axes[i][i] - 1.0).abs() < 1e-9) {
        return "celle de la brique".into();
    }
    format!("X du slot vers {}, Y vers {}, Z vers {}", direction(axes[0]), direction(axes[1]), direction(axes[2]))
}

/// Un id de slot libre, comme ceux de rBang : « sl- » et 7 caractères.
pub fn nouvel_id(slots: &[Slot], graine: &mut u64) -> String {
    id_libre("sl-", |s| slots.iter().any(|t| t.id == s), graine)
}

/// Un id libre à la manière de rBang : `prefixe` et 7 caractères en base 36, que
/// `pris` ne connaît pas.
pub fn id_libre(prefixe: &str, pris: impl Fn(&str) -> bool, graine: &mut u64) -> String {
    loop {
        let mut x = *graine | 1;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *graine = x;
        let mut s = String::from(prefixe);
        let mut y = x;
        for _ in 0..7 {
            s.push(char::from_digit((y % 36) as u32, 36).unwrap());
            y /= 36;
        }
        if !pris(&s) {
            return s;
        }
    }
}

/// Un slot neuf : à l'origine de la brique, orienté comme elle.
pub fn neuf(id: String, type_id: String) -> Slot {
    Slot { id, type_id, position: [0.0; 3], quaternion: DROIT, repetitions: Vec::new() }
}

/// La rotation qui amène l'axe Z sur la direction `d` (non nulle).
/// Les deux axes du croisillon d'un cardan d'arbre `u` (7.20) : a, la
/// perpendiculaire à u la plus proche de X (de Y si u est presque X), et
/// b = u × a. Le second type de la paire de la liaison porte a, le premier b.
pub fn axes_cardan(u: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let n = |v: [f64; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
        v.map(|x| x / l)
    };
    let u = n(u);
    let r = if u[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let k = r[0] * u[0] + r[1] * u[1] + r[2] * u[2];
    let a = n([r[0] - k * u[0], r[1] - k * u[1], r[2] - k * u[2]]);
    (a, [u[1] * a[2] - u[2] * a[1], u[2] * a[0] - u[0] * a[2], u[0] * a[1] - u[1] * a[0]])
}

pub fn depuis_z(d: [f64; 3]) -> Quat {
    let n = d.iter().map(|x| x * x).sum::<f64>().sqrt();
    if n < 1e-12 {
        return DROIT;
    }
    let d = d.map(|x| x / n);
    if d[2] > 1.0 - 1e-12 {
        return DROIT;
    }
    if d[2] < -1.0 + 1e-12 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    // Axe z × d, angle entre z et d
    let axe = [-d[1], d[0], 0.0];
    let na = (axe[0] * axe[0] + axe[1] * axe[1]).sqrt();
    let h = d[2].clamp(-1.0, 1.0).acos() / 2.0;
    [axe[0] / na * h.sin(), axe[1] / na * h.sin(), 0.0, h.cos()]
}
